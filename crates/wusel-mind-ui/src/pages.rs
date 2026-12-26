// SPDX-License-Identifier: GPL-3.0-or-later

//! What is on each page of the editor. Slots as in the menu around it: `tabs`, `main` (lines to
//! set), `list` and `story` (cards, and the chosen one in full), `act` (the main button first),
//! `more`, `help`.

use crate::editor::{At, CHARACTER, CHEATS, Editor, For, MAIN, PLAN, RULES, START, TRY, unit};
use crate::trial::{self, Beside};
use crate::words as w;
use std::rc::Rc;
use wusel_match::ai::{Cheat, Gift};
use wusel_mind::mind::{condition_text, deed_text, object_text, stage_text};
use wusel_mind::preview::End;
use wusel_mind::recipe::{
    IS, Is, MOST_PARTS, MOST_PAUSE, MOST_RULES, MOST_STAGE_MINUTES, MOST_STAGES, MOST_WANTS, Place, Problem, Rule, Stage, game_name,
};
use wusel_mind::words::{ACTS, ASKS, Act, Ask, GOALS, Of, TRAITS, Text, Unit, things};
use wusel_mind::{play, script, styles};
use wusel_ui::{node::*, page::*, screen::Room};

impl Editor {
    /// The page as it is now. Its id is `mind`.
    pub fn page(&self) -> Page {
        let p = match self.at.last() {
            None => self.tab_page(),
            Some(At::Stage(i)) => self.stage_page(*i),
            Some(At::Rule(i)) => self.rule_page(*i),
            Some(At::When(r, i)) => self.when_page(*r, *i),
            Some(At::Then(r, i)) => self.then_page(*r, *i),
            Some(At::List(f)) => self.list_page(*f),
            Some(At::Result) => self.result_page(),
            Some(At::Script) => self.script_page(),
            Some(At::Words(n)) => self.words_page(*n),
        };
        p.with("help", Body::Explain(2)).back(self.say(&w::DONE))
    }

    fn new_page(&self, title: &str, note: &str) -> Page {
        Page::new("mind", "mind", title).note(note)
    }

    // ---- pieces ----

    fn button(&self, name: &str, text: &Text, help: Option<&Text>, sign: Option<Sign>) -> Item {
        let help = help.map_or("", |h| self.say(h)).into();
        Item { rank: Rank::Small, help, sign, ..Item::new(self.id(name), self.say(text)) }
    }

    /// The one the page is about: it has a key.
    fn main(&self, name: &str, text: &Text, help: Option<&Text>, sign: Option<Sign>) -> Item {
        Item { rank: Rank::Main, key: Some(MAIN), ..self.button(name, text, help, sign) }
    }

    fn begin_button(&self) -> Item {
        self.main("begin", &w::BEGIN, Some(&w::BEGIN_HELP), Some(Sign::Right))
    }

    fn act(&self, items: Vec<Item>) -> Body {
        Body::Items(Items::new("mind act", items))
    }

    /// Whatever else there is to press, and the way back in time.
    fn more(&self, mut items: Vec<Item>) -> Body {
        if !self.past.is_empty() {
            items.push(self.button("undo", &w::UNDO, Some(&w::UNDO_HELP), Some(Sign::Left)));
        }
        if !self.future.is_empty() {
            items.push(self.button("redo", &w::REDO, Some(&w::REDO_HELP), Some(Sign::Right)));
        }
        Body::Items(Items::new("mind more", items))
    }

    fn with_more(&self, p: Page, items: Vec<Item>) -> Page {
        match self.more(items) {
            Body::Items(l) if l.items.is_empty() => p,
            b => p.with("more", b),
        }
    }

    fn line(&self, name: &str, text: &Text, help: &Text, value: Value) -> Entry {
        Entry::new(self.id(name), self.say(text), self.say(help), value)
    }

    fn head(&self, name: &str, text: &Text) -> Entry {
        Entry::new(self.id(name), self.say(text), "", Value::Head)
    }

    fn press(&self, name: &str, text: &Text, help: &Text, on_it: &str) -> Entry {
        self.line(name, text, help, Value::Press(on_it.into()))
    }

    fn slider(&self, v: i64, from: i64, to: i64, step: i64, u: Unit) -> Value {
        Value::Slider { v: v as f32, from: from as f32, to: to as f32, step: step as f32, unit: unit(u, &self.with.language).into() }
    }

    fn choice(&self, names: impl IntoIterator<Item = String>, at: usize) -> Value {
        Value::Choice { names: names.into_iter().map(Rc::from).collect(), at }
    }

    fn typed(&self, text: &str) -> Value {
        Value::Text { text: text.into(), hint: "".into(), most: wusel_mind::recipe::MOST_NAME }
    }

    fn traits(&self, character: &std::collections::BTreeMap<String, i64>, prefix: &str) -> Vec<Entry> {
        let games = self.recipe.game_ids();
        let here = TRAITS.iter().filter(|t| t.games.iter().any(|g| games.contains(g)));
        here.map(|t| {
            let v = character.get(t.name).copied().unwrap_or(50);
            let value = self.slider(v, 0, 100, 5, Unit::Count);
            Entry { changed: v != 50, ..self.line(&format!("{prefix}:{}", t.name), &t.text, &t.help, value) }
        })
        .collect()
    }

    fn problems_of(&self, place: Option<Place>) -> Vec<Entry> {
        let mut out: Vec<Entry> = Vec::new();
        // (those of the program have a page of their own)
        let here = |p: &&Problem| !matches!(p.place, Place::Script(_)) && place.is_none_or(|x| x == p.place);
        for (n, p) in self.problems.iter().filter(here).enumerate() {
            if out.is_empty() {
                out.push(self.head("problems", &w::UNKNOWN));
            }
            let line = Entry::new(
                self.id(&format!("problem:{n}")),
                &p.text(&self.with.language),
                self.say(&w::UNKNOWN_HELP),
                Value::Press("".into()),
            );
            out.push(line);
        }
        out
    }

    // ---- the tabs ----

    fn tab_page(&self) -> Page {
        let tabs = Pick {
            id: self.id("tabs"),
            name: "".into(),
            names: w::TABS.iter().map(|t| Rc::from(self.say(t))).collect(),
            at: self.tab,
            help: self.say(&w::TABS_HELP).into(),
            tabs: true,
            key: None,
            notes: Vec::new(),
        };
        let note = if self.tab == CHEATS { self.say(&w::CHEATS_SEEN) } else { "" };
        let p = self.new_page(&self.recipe.name, note).with("tabs", Body::Pick(tabs));
        match self.tab {
            PLAN => self.cards(p, false),
            RULES => self.cards(p, true),
            tab => {
                let lines = match tab {
                    START => self.start_lines(),
                    CHARACTER => self.traits(&self.recipe.character, "trait"),
                    CHEATS => self.cheat_lines(),
                    _ => self.try_lines(),
                };
                let first = lines.first().map_or(Id::NONE, |l| l.id);
                let p = p.with("main", Body::Options(lines.into())).with("act", self.act(vec![self.begin_button()]));
                self.with_more(p, Vec::new()).first(first)
            }
        }
    }

    fn start_lines(&self) -> Vec<Entry> {
        let mut out = vec![
            self.line("name", &w::NAME, &w::NAME_HELP, self.typed(&self.recipe.name)),
            self.press("style", &w::STYLE, &w::STYLE_HELP, self.say(&w::CHOOSE)),
            self.press("share", &w::SHARE, &w::SHARE_HELP, ""),
            self.press("paste", &w::PASTE, &w::PASTE_HELP, ""),
        ];
        // one game is no choice
        if play::GAMES.len() > 1 {
            out.push(self.head("games", &w::GAMES));
            out.extend(play::GAMES.iter().map(|g| {
                let name = game_name(*g);
                let on = self.recipe.games.iter().any(|x| x == name);
                Entry::new(self.id(&format!("game:{name}")), g.title(), self.say(&w::GAMES_HELP), Value::Switch(on))
            }));
        }
        let lines = self.recipe.script.lines().count();
        let there = match self.mistakes().count() {
            _ if lines == 0 => "+".into(),
            0 => format!("{}: {lines}", self.say(&w::LINES)),
            n => format!("{}: {n}", self.say(&w::MISTAKES)),
        };
        out.push(self.head("scripts", &w::FOR_AUTHORS));
        out.push(self.press("script", &w::SCRIPT, &w::SCRIPT_HELP, &there));
        out.extend(self.problems_of(None));
        out
    }

    fn mistakes(&self) -> impl Iterator<Item = &Problem> {
        self.problems.iter().filter(|p| matches!(p.place, Place::Script(_)))
    }

    /// The program: what is wrong with it, what can be done with it, and all of its text.
    fn script_page(&self) -> Page {
        let text = &self.recipe.script;
        let l = &self.with.language;
        let mut lines = Vec::new();
        for (n, p) in self.mistakes().enumerate() {
            lines.push(Entry::new(self.id(&format!("mistake:{n}")), &p.text(l), &p.name, Value::Press("".into())));
        }
        lines.push(self.press("script-words", &w::WORDS, &w::WORDS_HELP, ""));
        lines.push(self.press("script-paste", &w::PASTE_SCRIPT, &w::PASTE_SCRIPT_HELP, ""));
        if !text.is_empty() {
            lines.push(self.press("script-copy", &w::COPY_SCRIPT, &w::COPY_SCRIPT_HELP, ""));
            lines.push(self.press("script-delete", &w::DELETE, &w::DELETE_HELP, ""));
        }
        let first = lines.first().map_or(Id::NONE, |l| l.id);
        let story = match text.is_empty() {
            true => Body::Story { title: self.say(&w::NO_LINES).into(), text: self.say(&w::ABOUT_SCRIPTS).into(), pic: None },
            false => Body::Story {
                title: format!("{}: {}", self.say(&w::LINES), text.lines().count()).into(),
                text: plain(&indented(text)).into(),
                pic: None,
            },
        };
        let p = self.new_page(self.say(&w::SCRIPT), &self.recipe.name).with("main", Body::Options(lines.into())).with("story", story);
        self.with_more(p.with("act", self.act(vec![self.begin_button()])), Vec::new()).first(first)
    }

    /// Everything a program can say.
    fn words_page(&self, chosen: usize) -> Page {
        let l = &self.with.language;
        let name = |r: &script::Row| if r.takes.is_some() { format!("{}()", r.path()) } else { r.path() };
        let one = |(n, r): (usize, &script::Row)| {
            Entry::new(self.id(&format!("word:{n}")), &name(r), &r.says(l).replace('`', ""), Value::Press("".into()))
        };
        let lines: Vec<Entry> = script::ROWS.iter().enumerate().map(one).collect();
        let first = lines.get(chosen).map_or(Id::NONE, |l| l.id);
        let p = self.new_page(self.say(&w::WORDS), self.say(&w::WORDS_HELP)).with("main", Body::Options(lines.into())).first(first);
        let Some(r) = script::ROWS.get(chosen) else { return p };
        let text = format!("{}\n\n{}", r.says(l).replace('`', ""), r.example.replace("  ", "\n"));
        p.with("story", Body::Story { title: r.written().into(), text: plain(&text).into(), pic: None })
    }

    fn cheat_lines(&self) -> Vec<Entry> {
        let mut out = Vec::new();
        for c in Cheat::ALL {
            let (name, help) = w::cheat(c);
            let on = self.recipe.has_cheat(c);
            out.push(self.line(&format!("cheat:{}", c.name()), &name, &help, Value::Switch(on)));
            if let Some(g) = self.recipe.gift(c).filter(|_| on) {
                let amount = self.slider(g.amount.into(), 1, Gift::most(c).into(), 1, Unit::Count);
                out.push(self.line(&format!("amount:{}", c.name()), &w::AMOUNT, &help, amount));
                let (from, to) = Gift::SECONDS;
                let unit = format!(" {}", self.say(&w::SECONDS)).into();
                // (nobody needs an hour here; what a recipe has stays until it is moved)
                let to = f32::from(to.min(600).max(g.seconds));
                let every = Value::Slider { v: g.seconds.into(), from: from.into(), to, step: 30.0, unit };
                out.push(self.line(&format!("every:{}", c.name()), &w::EVERY, &help, every));
            }
        }
        out
    }

    fn try_lines(&self) -> Vec<Entry> {
        let t = &self.trial;
        let language = &self.with.language;
        let games = trial::games_here(&self.recipe, self.with.book.as_ref());
        let game = t.game(&self.recipe, self.with.book.as_ref());
        let styles = game.map_or(Vec::new(), styles::of).into_iter().map(|s| wusel_mind::words::say(&s.name, language).to_owned());
        let against =
            [&w::NOBODY, &w::GAMES_OWN, &w::ITSELF_BEFORE].map(|t| self.say(t).to_owned()).into_iter().chain(styles).collect::<Vec<_>>();
        // (a style of another game is not among them)
        let chosen = Some(t.against.at()).filter(|n| *n < against.len()).unwrap_or(1);
        let beside = Beside::ALL.iter().position(|b| *b == t.beside).unwrap_or(0);
        let mut out = vec![
            self.line("against", &w::OPPONENT, &w::OPPONENT_HELP, self.choice(against, chosen)),
            self.line(
                "level",
                &w::LEVEL,
                &w::LEVEL_HELP,
                self.choice(w::LEVELS.iter().map(|l| self.say(l).to_owned()), t.level.saturating_sub(1).into()),
            ),
            self.line("minutes", &w::LENGTH, &w::LENGTH_HELP, self.slider(t.minutes.into(), 5, 90, 5, Unit::Minutes)),
            self.line("map", &w::MAP, &w::MAP_HELP, self.slider(t.map.into(), 1, 20, 1, Unit::Count)),
            self.line("beside", &w::BESIDE, &w::BESIDE_HELP, self.choice(w::BESIDES.iter().map(|l| self.say(l).to_owned()), beside)),
        ];
        if games.len() > 1 {
            let at = games.iter().position(|g| Some(*g) == game).unwrap_or(0);
            out.insert(0, self.line("in", &w::GAME, &w::GAME_HELP, self.choice(games.iter().map(|g| g.title().to_owned()), at)));
        }
        if !t.reports().is_empty() {
            out.push(self.press("result", &w::RESULT, &w::BEGIN_HELP, ""));
        }
        if game.is_none() {
            out.push(Entry { off: true, ..self.press("no-files", &w::NO_FILES, &w::NO_FILES, "") });
        }
        out
    }

    /// The plan or the rules as cards.
    fn cards(&self, p: Page, rules: bool) -> Page {
        let count = if rules { self.recipe.rules.len() } else { self.recipe.plan.len() };
        let (new, new_help, most) =
            if rules { (&w::NEW_RULE, &w::NEW_RULE_HELP, MOST_RULES) } else { (&w::NEW_STAGE, &w::NEW_STAGE_HELP, MOST_STAGES) };
        if count == 0 {
            let text = self.say(if rules { &w::NO_RULES } else { &w::NO_STAGES });
            let story = Body::Story { title: self.say(&w::TABS[self.tab]).into(), text: text.into(), pic: None };
            let act = vec![self.main("new", new, Some(new_help), Some(Sign::Plus))];
            return self.with_more(p.with("story", story).with("act", self.act(act)), Vec::new());
        }
        let chosen = self.chosen[usize::from(rules)].min(count - 1);
        let card = |n: usize| {
            let (kind, name, note, on, text) = if rules {
                let r = &self.recipe.rules[n];
                ("rule", self.rule_name(r), self.rule_note(r), r.on, self.rule_text(r))
            } else {
                let s = &self.recipe.plan[n];
                ("stage", stage_text(&self.recipe, n, &self.with.language), self.stage_note(s), s.on, self.stage_words(s))
            };
            Item {
                badge: (n + 1).to_string().into(),
                note: if on { note } else { self.say(&w::IS_OFF).into() }.into(),
                sign: (!on).then_some(Sign::Cross),
                help: text.join(" · ").into(),
                ..Item::new(self.id(&format!("{kind}:{n}")), &name)
            }
        };
        let items: Vec<Item> = (0..count).map(card).collect();
        let first = items[chosen].id;
        let (title, text) = if rules {
            let r = &self.recipe.rules[chosen];
            (self.rule_name(r), self.rule_text(r))
        } else {
            (stage_text(&self.recipe, chosen, &self.with.language), self.stage_words(&self.recipe.plan[chosen]))
        };
        // the names are what somebody typed: no emphasis in them
        let story = Body::Story { title: title.into(), text: plain(&text.join("\n")).into(), pic: None };
        let list = Items { chosen: Some(chosen), ..Items::new(if rules { "mind rules" } else { "mind stages" }, items) };
        let mut act = vec![self.main("change", &w::CHANGE, None, Some(Sign::Gear))];
        if count < most {
            act.push(self.button("new", new, Some(new_help), Some(Sign::Plus)));
        }
        let mut more = Vec::new();
        if chosen > 0 {
            more.push(self.button("earlier", &w::EARLIER, Some(&w::MOVE_HELP), Some(Sign::Up)));
        }
        if chosen + 1 < count {
            more.push(self.button("later", &w::LATER, Some(&w::MOVE_HELP), Some(Sign::Down)));
        }
        let p = p.with("list", Body::Items(list)).with("story", story).with("act", self.act(act));
        self.with_more(p, more).first(first)
    }

    // ---- texts ----

    /// What a rule is called: its name, or what it does.
    fn rule_name(&self, r: &Rule) -> String {
        if !r.name.is_empty() {
            return r.name.clone();
        }
        r.then.first().map_or_else(|| self.say(&w::NOTHING).into(), |d| deed_text(d, &self.recipe, &self.with.language))
    }

    /// What it does, or if that is its name already how much it asks for. Cards are narrow.
    fn rule_note(&self, r: &Rule) -> String {
        match r.then.first().and_then(|d| Act::named(&d.act)) {
            Some(act) if !r.name.is_empty() => wusel_mind::words::say(&act.words().text, &self.with.language).into(),
            _ if r.when.is_empty() => self.say(&w::ALWAYS).into(),
            _ => format!("{}: {}", self.say(&w::CONDITIONS), r.when.len()),
        }
    }

    /// All of it, in lines.
    fn rule_text(&self, r: &Rule) -> Vec<String> {
        let l = &self.with.language;
        let mut out = Vec::new();
        let when: Vec<String> = r.when.iter().map(|c| condition_text(c, &self.recipe, l)).collect();
        out.push(format!("{}: {}", self.say(&w::WHEN), if when.is_empty() { self.say(&w::ALWAYS).to_owned() } else { when.join(" + ") }));
        let then: Vec<String> = r.then.iter().map(|d| deed_text(d, &self.recipe, l)).collect();
        out.push(format!("{}: {}", self.say(&w::THEN), if then.is_empty() { self.say(&w::NOTHING).to_owned() } else { then.join(" + ") }));
        if r.pause > 0 {
            out.push(format!("{}: {}", self.say(&w::PAUSE), wusel_mind::mind::number_text(r.pause, Unit::Minutes, l)));
        }
        if r.times > 0 {
            out.push(format!("{}: {}", self.say(&w::TIMES), r.times));
        }
        out
    }

    fn stage_note(&self, s: &Stage) -> String {
        if s.minutes > 0 {
            format!("{} {}", self.say(&w::STAGE_MINUTES), wusel_mind::mind::number_text(s.minutes, Unit::Minutes, &self.with.language))
        } else {
            String::new()
        }
    }

    fn stage_words(&self, s: &Stage) -> Vec<String> {
        let wants: Vec<String> = s.want.iter().map(|x| self.want_text(&x.what, Some(x.count))).collect();
        let mut out = vec![if wants.is_empty() { self.say(&w::NOTHING).to_owned() } else { wants.join(", ") }];
        out.extend(Some(self.stage_note(s)).filter(|n| !n.is_empty()));
        if !s.character.is_empty() {
            out.push(self.say(&w::OWN_CHARACTER).into());
        }
        out
    }

    /// `6 × Sawmill`, `Soldiers: 60`, or only the name.
    fn want_text(&self, what: &str, count: Option<i64>) -> String {
        let l = &self.with.language;
        match GOALS.iter().find(|g| g.0 == what) {
            Some(g) => match count {
                Some(n) => format!("{}: {}", self.say(&g.5), wusel_mind::mind::number_text(n, g.1, l)),
                None => self.say(&g.5).into(),
            },
            None => {
                let name = object_text(Of::Building, what, &self.recipe, l);
                count.map_or(name.clone(), |n| format!("{n}\u{a0}×\u{a0}{name}"))
            }
        }
    }

    // ---- one stage, one rule ----

    /// Its place in the list, copy and delete, under everything that can be set.
    fn last_lines(&self, at: usize, count: usize, most: usize) -> Vec<Entry> {
        let mut out = Vec::new();
        if count > 1 {
            out.push(self.line("place", &w::PLACE, &w::MOVE_HELP, self.choice((1..=count).map(|n| n.to_string()), at)));
        }
        if count < most {
            out.push(self.press("copy", &w::COPY, &w::COPY_HELP, ""));
        }
        out.push(self.press("delete", &w::DELETE, &w::DELETE_HELP, ""));
        out
    }

    fn lines_page(&self, title: &str, lines: Vec<Entry>) -> Page {
        let first = lines.first().map_or(Id::NONE, |l| l.id);
        let p = self.new_page(title, &self.recipe.name).with("main", Body::Options(lines.into()));
        let act = self.act(vec![self.main("done", &w::DONE, None, Some(Sign::Check))]);
        self.with_more(p.with("act", act), Vec::new()).first(first)
    }

    fn stage_page(&self, i: usize) -> Page {
        let Some(s) = self.recipe.plan.get(i) else { return self.tab_page() };
        let mut lines = vec![
            self.line("name", &w::NAME, &w::STAGE_NAME_HELP, self.typed(&s.name)),
            self.line(
                "minutes",
                &w::STAGE_MINUTES,
                &w::STAGE_MINUTES_HELP,
                self.slider(s.minutes, 0, MOST_STAGE_MINUTES, 1, Unit::Minutes),
            ),
            self.head("wants", &w::WANTS),
        ];
        for (n, x) in s.want.iter().enumerate() {
            let goal = GOALS.iter().find(|g| g.0 == x.what);
            let (help, value) = match goal {
                Some(g) => (&g.6, self.slider(x.count, 0, g.2.min(if g.1 == Unit::Percent { 1000 } else { 500 }).max(x.count), g.3, g.1)),
                None => (&w::WANT_HELP, self.slider(x.count, 0, x.count.max(20), 1, Unit::Count)),
            };
            lines.push(Entry::new(self.id(&format!("want:{n}")), &self.want_text(&x.what, None), self.say(help), value));
        }
        if s.want.len() < MOST_WANTS {
            lines.push(self.press("want-new", &w::ADD_WANT, &w::ADD_WANT_HELP, "+"));
        }
        let own = !s.character.is_empty();
        lines.push(self.line("own", &w::OWN_CHARACTER, &w::OWN_CHARACTER_HELP, Value::Switch(own)));
        if own {
            lines.extend(self.traits(&s.character, "trait"));
        }
        lines.push(self.line("on", &w::ON, &w::OFF_HELP, Value::Switch(s.on)));
        lines.extend(self.last_lines(i, self.recipe.plan.len(), MOST_STAGES));
        lines.extend(self.problems_of(Some(Place::Stage(i))));
        self.lines_page(&stage_text(&self.recipe, i, &self.with.language), lines)
    }

    fn rule_page(&self, i: usize) -> Page {
        let Some(r) = self.recipe.rules.get(i) else { return self.tab_page() };
        let l = &self.with.language;
        let change = self.say(&w::CHANGE);
        let mut lines = vec![self.line("name", &w::NAME, &w::RULE_NAME_HELP, self.typed(&r.name)), self.head("whens", &w::WHEN)];
        for (n, c) in r.when.iter().enumerate() {
            let help = Ask::named(&c.ask).map_or("", |a| self.say(&a.words().help));
            lines.push(Entry::new(self.id(&format!("when:{n}")), &condition_text(c, &self.recipe, l), help, Value::Press(change.into())));
        }
        if r.when.len() < MOST_PARTS {
            lines.push(self.press("when-new", &w::ADD_WHEN, &w::ADD_WHEN_HELP, "+"));
        }
        lines.push(self.head("thens", &w::THEN));
        for (n, d) in r.then.iter().enumerate() {
            let help = Act::named(&d.act).map_or("", |a| self.say(&a.words().help));
            lines.push(Entry::new(self.id(&format!("then:{n}")), &deed_text(d, &self.recipe, l), help, Value::Press(change.into())));
        }
        if r.then.len() < MOST_PARTS {
            lines.push(self.press("then-new", &w::ADD_THEN, &w::ADD_THEN_HELP, "+"));
        }
        lines.push(self.line("pause", &w::PAUSE, &w::PAUSE_HELP, self.slider(r.pause, 0, MOST_PAUSE, 1, Unit::Minutes)));
        lines.push(self.line("times", &w::TIMES, &w::TIMES_HELP, self.slider(r.times, 0, r.times.max(20), 1, Unit::Count)));
        lines.push(self.line("on", &w::ON, &w::OFF_HELP, Value::Switch(r.on)));
        lines.extend(self.last_lines(i, self.recipe.rules.len(), MOST_RULES));
        lines.extend(self.problems_of(Some(Place::Rule(i))));
        self.lines_page(&self.rule_name(r), lines)
    }

    /// The line "which one", if there is something to say.
    fn of_line(&self, of: Of, now: &str, help: &Text) -> Option<Entry> {
        let few = self.few(of);
        let l = &self.with.language;
        match of {
            Of::Nothing => None,
            Of::Building | Of::Good => Some(self.press("of", &w::ABOUT, help, &object_text(of, now, &self.recipe, l))),
            _ => {
                let at = few.iter().position(|f| f == now).unwrap_or(0);
                let names: Vec<String> = few.iter().map(|f| object_text(of, f, &self.recipe, l)).collect();
                Some(self.line("of", &w::ABOUT, help, self.choice(names, at)))
            }
        }
    }

    fn when_page(&self, r: usize, i: usize) -> Page {
        let Some(c) = self.recipe.rules.get(r).and_then(|x| x.when.get(i)) else { return self.tab_page() };
        let mut lines = Vec::new();
        match Ask::named(&c.ask).map(|a| a.words()) {
            None => lines.push(self.press("ask", &w::QUESTION, &w::UNKNOWN_HELP, &c.ask)),
            Some(a) => {
                lines.push(self.press("ask", &w::QUESTION, &a.help, self.say(&a.text)));
                lines.extend(self.of_line(a.of, &c.of, &a.help));
                let all = Is::of(a.unit);
                let at = all.iter().position(|x| x.name() == c.is).unwrap_or(0);
                // chance has nothing to compare
                if a.it != Ask::Chance {
                    let names = all.iter().map(|x| self.say(&IS[*x as usize].2).to_owned());
                    lines.push(self.line("is", &w::COMPARE, &a.help, self.choice(names, at)));
                }
                if a.unit != Unit::YesNo {
                    lines.push(self.line(
                        "than",
                        &w::NUMBER,
                        &a.help,
                        self.slider(c.than, a.from.min(c.than), a.to.max(c.than), a.step, a.unit),
                    ));
                }
            }
        }
        lines.push(self.press("delete", &w::DELETE, &w::DELETE_HELP, ""));
        self.lines_page(&condition_text(c, &self.recipe, &self.with.language), lines)
    }

    fn then_page(&self, r: usize, i: usize) -> Page {
        let Some(d) = self.recipe.rules.get(r).and_then(|x| x.then.get(i)) else { return self.tab_page() };
        let mut lines = Vec::new();
        match Act::named(&d.act).map(|a| a.words()) {
            None => lines.push(self.press("ask", &w::ACTION, &w::UNKNOWN_HELP, &d.act)),
            Some(a) => {
                lines.push(self.press("ask", &w::ACTION, &a.help, self.say(&a.text)));
                lines.extend(self.of_line(a.of, &d.of, &a.help));
                for (name, n, v) in [("n", &a.n, d.n), ("minutes", &a.minutes, d.minutes)] {
                    if let Some(n) = n {
                        lines.push(self.line(name, &n.text, &a.help, self.slider(v, n.from.min(v), n.to.max(v), n.step, n.unit)));
                    }
                }
            }
        }
        lines.push(self.press("delete", &w::DELETE, &w::DELETE_HELP, ""));
        self.lines_page(&deed_text(d, &self.recipe, &self.with.language), lines)
    }

    // ---- lists to choose from ----

    fn list_page(&self, f: For) -> Page {
        let games = self.recipe.game_ids();
        let here = |g: &[wusel_match::GameId]| g.iter().any(|g| games.contains(g));
        let rule = |r: usize| self.recipe.rules.get(r);
        // name in the recipe, name to show, help
        let one = |name: &str, text: &str, help: &str| (name.to_owned(), text.to_owned(), help.to_owned());
        let (title, all, now): (&Text, Vec<(String, String, String)>, String) = match f {
            For::Style => {
                // those of its games; it stays a mind for these games
                let mut all: Vec<&styles::Style> = styles::STYLES.iter().filter(|s| here(&[s.game])).collect();
                if all.is_empty() {
                    all.extend(&styles::STYLES);
                }
                let name = |s: &styles::Style| {
                    if games.len() == 1 { self.say(&s.name).to_owned() } else { format!("{} – {}", self.say(&s.name), s.game.title()) }
                };
                (&w::STYLE, all.into_iter().map(|s| one(s.id, &name(s), self.say(&s.about))).collect(), String::new())
            }
            For::Want(i) => {
                let had: Vec<&str> = self.recipe.plan.get(i).map_or(Vec::new(), |s| s.want.iter().map(|x| x.what.as_str()).collect());
                let goals = GOALS.iter().map(|g| one(g.0, self.say(&g.5), self.say(&g.6)));
                let buildings = things(Of::Building, &games).into_iter().map(|t| one(t.name, self.say(&t.text), ""));
                (&w::ADD_WANT, goals.chain(buildings).filter(|x| !had.contains(&x.0.as_str())).collect(), String::new())
            }
            For::Ask(r, i) => {
                let all = ASKS.iter().filter(|a| here(a.games)).map(|a| one(a.name, self.say(&a.text), self.say(&a.help))).collect();
                (&w::QUESTION, all, rule(r).and_then(|x| x.when.get(i)).map_or(String::new(), |c| c.ask.clone()))
            }
            For::Deed(r, i) => {
                let all = ACTS.iter().filter(|a| here(a.games)).map(|a| one(a.name, self.say(&a.text), self.say(&a.help))).collect();
                (&w::ACTION, all, rule(r).and_then(|x| x.then.get(i)).map_or(String::new(), |d| d.act.clone()))
            }
            For::AskOf(r, i) => {
                let c = rule(r).and_then(|x| x.when.get(i)).cloned().unwrap_or_default();
                let of = Ask::named(&c.ask).map_or(Of::Nothing, |a| a.words().of);
                (&w::ABOUT, things(of, &games).iter().map(|t| one(t.name, self.say(&t.text), "")).collect(), c.of)
            }
            For::DeedOf(r, i) => {
                let d = rule(r).and_then(|x| x.then.get(i)).cloned().unwrap_or_default();
                let of = Act::named(&d.act).map_or(Of::Nothing, |a| a.words().of);
                (&w::ABOUT, things(of, &games).iter().map(|t| one(t.name, self.say(&t.text), "")).collect(), d.of)
            }
        };
        let chosen = all.iter().position(|a| a.0 == now);
        let items: Vec<Item> = all
            .iter()
            .map(|(name, text, help)| Item { help: help.as_str().into(), ..Item::new(self.id(&format!("one:{name}")), text) })
            .collect();
        let first = items.get(chosen.unwrap_or(0)).map_or(Id::NONE, |i| i.id);
        let list = Items { chosen, ..Items::new("mind one", items) };
        self.new_page(self.say(title), &self.recipe.name).with("list", Body::Items(list)).first(first)
    }

    // ---- what came out ----

    fn result_page(&self) -> Page {
        let t = &self.trial;
        let shown = Rc::new(self.shown());
        let title = self.say(&w::TABS[TRY]);
        let mut p = self.new_page(title, &shown.status).with("main", Body::Own(Rc::new(move |room: &Room| result(&shown, room))));
        let act = if t.is_running() {
            self.main("stop", &w::STOP, None, Some(Sign::Cross))
        } else {
            self.main("begin", &w::AGAIN, Some(&w::BEGIN_HELP), Some(Sign::Right))
        };
        p = p.with("act", self.act(vec![act]));
        p.first(self.id("minute"))
    }

    fn shown(&self) -> Shown {
        let t = &self.trial;
        let l = &self.with.language;
        let reports = t.reports();
        let (minute, last) = t.minute();
        let end = reports.iter().find_map(|r| r.end.as_ref().filter(|_| !t.is_running()));
        let status = match end {
            None => format!("{} {}", self.say(&w::RUNNING), wusel_mind::mind::number_text(last as i64, Unit::Minutes, l)),
            Some(End::Played) if t.alone => self.say(&w::PLAYED_ALONE).into(),
            Some(End::Played) => self.say(&w::PLAYED).into(),
            Some(End::Won) => self.say(&w::WON).into(),
            Some(End::Lost) => self.say(&w::LOST).into(),
            Some(End::Limit) => self.say(&w::LIMIT).into(),
            Some(End::Cancelled) => self.say(&w::CANCELLED).into(),
            Some(End::Failed(why)) => format!("{} {why}", self.say(&w::FAILED)),
        };
        let mut people = vec![(self.say(&w::THIS).to_owned(), trial::THIS)];
        if !t.alone {
            people.push((self.say(&w::OTHER).to_owned(), trial::OPPONENT));
        }
        if reports.len() > 1 {
            people.push((self.say(&w::BEFORE).to_owned(), trial::BEFORE));
        }
        let second = (minute * 60.0) as u32;
        let now = |run: usize, player: usize, c: usize| {
            let p = reports.get(run)?.points.iter().rev().find(|p| p.second <= second)?;
            Some(trial::value(p.players.get(player)?, c))
        };
        let curve = |c: usize| {
            let mut numbers = vec![now(0, 0, c)];
            if !t.alone {
                numbers.push(now(0, 1, c));
            }
            if reports.len() > 1 {
                numbers.push(now(1, 0, c));
            }
            Curve {
                name: self.say(&w::CURVES[c]).into(),
                top: trial::top(trial::most(&reports, t.alone, c)),
                numbers: numbers.into_iter().map(|n| n.unwrap_or(0)).collect(),
            }
        };
        let stages = reports.first().map_or(Vec::new(), |r| r.stages());
        let recipe = &t.played;
        let mut rows = Vec::new();
        for i in 0..recipe.plan.len() {
            let from = stages.iter().find(|s| s.0 == i).map(|s| s.1);
            let note =
                from.map_or_else(|| self.say(&w::NOT_REACHED).into(), |s| wusel_mind::mind::number_text((s / 60).into(), Unit::Minutes, l));
            rows.push(Row {
                head: (i == 0).then(|| self.say(&w::TABS[PLAN]).into()),
                name: stage_text(recipe, i, l),
                pic: trial::stage_pic(i),
                note,
            });
        }
        for (i, r) in recipe.rules.iter().enumerate() {
            let times = reports.first().map_or(0, |x| x.rule(i).len());
            let note = match (times, t.trouble(i)) {
                (0, Some(why)) => why.text(l).to_owned(),
                (0, None) => self.say(&w::NEVER).into(),
                (n, _) => format!("{n} ×"),
            };
            rows.push(Row {
                head: (i == 0).then(|| self.say(&w::TABS[RULES]).into()),
                name: self.rule_name(r),
                pic: trial::rule_pic(i),
                note,
            });
        }
        // what the program has said until then: the last of it
        let said = reports.first().map_or(&[][..], |r| &r.said[..]);
        let said: Vec<&script::Said> = said.iter().filter(|s| s.second <= second + 60).collect();
        let said = said.iter().skip(said.len().saturating_sub(8)).map(|s| {
            let when = wusel_mind::mind::number_text((s.second / 60).into(), Unit::Minutes, l);
            if s.is_error { format!("{when}: {}: {}", self.say(&w::MISTAKES), s.text) } else { format!("{when}: {}", s.text) }
        });
        let without: Vec<String> = t.without_place().iter().map(|b| object_text(Of::Building, b, recipe, l)).collect();
        Shown {
            status,
            people,
            maps: reports.len(),
            size: reports.first().and_then(|r| r.pictures.first()).map_or((260, 160), |p| (p.width, p.height)),
            minute: (self.id("minute"), self.say(&w::MINUTE).into(), self.say(&w::MINUTE_HELP).into(), minute, last),
            unit: unit(Unit::Minutes, l),
            curves: (0..4).map(curve).collect(),
            rows,
            said: (self.say(&w::SCRIPT).into(), said.collect()),
            without: if without.is_empty() { String::new() } else { format!("{} {}", self.say(&w::NO_PLACE), without.join(", ")) },
        }
    }
}

/// Text for a story, as it is.
fn plain(s: &str) -> String {
    s.replace('\\', "\\\\").replace('*', "\\*")
}

/// Lines of a program: what stands further in stays there.
fn indented(s: &str) -> String {
    let one = |l: &str| {
        let rest = l.trim_start();
        let depth: usize = l[..l.len() - rest.len()].chars().map(|c| if c == '\t' { 4 } else { 1 }).sum();
        "\u{a0}".repeat(depth) + rest
    };
    s.lines().map(one).collect::<Vec<_>>().join("\n")
}

/// Everything on the page of a try, in words and numbers.
struct Shown {
    status: String,
    /// Who has which colour.
    people: Vec<(String, [u8; 3])>,
    maps: usize,
    size: (usize, usize),
    /// Id, name, help, where it is, and the last there is.
    minute: (Id, String, String, f32, f32),
    unit: String,
    curves: Vec<Curve>,
    rows: Vec<Row>,
    /// Heading, and lines.
    said: (String, Vec<String>),
    without: String,
}

struct Curve {
    name: String,
    top: u32,
    /// In the order of the people.
    numbers: Vec<u32>,
}

/// A stage or rule, with a strip that shows when it was.
struct Row {
    head: Option<String>,
    name: String,
    pic: wusel_ui::draw::Pic,
    note: String,
}

fn chip(c: [u8; 3]) -> Node {
    Node::new(Kind::Disc { color: Some([c[0], c[1], c[2], 255]), text: "".into() }).width(Len::Units(22.0)).height(Len::Units(22.0))
}

/// A picture over all the width there is.
fn wide_picture(pic: wusel_ui::draw::Pic, high: f32) -> Node {
    let kind = Kind::Picture { pic, fit: Fit::Whole, tint: Tone::Is([255; 4]), radius: 0.0 };
    Node::new(kind).wide().height(Len::Units(high))
}

fn result(s: &Shown, room: &Room) -> Node {
    let mut all = Vec::new();
    let narrow = room.w < 1000.0;
    // the maps, and who is who
    let high = if room.h < 820.0 { 200.0 } else { 280.0 };
    let wide = high * s.size.0 as f32 / s.size.1.max(1) as f32;
    let mut top: Vec<Node> = Vec::new();
    for i in 0..s.maps {
        // the first is this one, the second the older version, which has the last colour
        let name = if i == 0 { s.people.first() } else { s.people.last() };
        let mut kids = vec![picture(trial::map_pic(i), wide, high)];
        if s.maps > 1 {
            kids.extend(name.map(|n| note(&n.0).centered().wide()));
        }
        top.push(column(kids).gap(4.0));
    }
    let who = s.people.iter().map(|(name, c)| row(vec![chip(*c), label(name)]).gap(12.0)).collect();
    top.push(column(who).gap(6.0));
    all.push(turning(top).gap(24.0).align(Align::Center, Align::Start));
    let (id, name, help, at, last) = &s.minute;
    all.push(setting(*id, name, slider_in(&s.unit, *at, 0.0, last.max(1.0), 0.5)).help(help));
    // four small charts with the same time axis
    const SCALE: f32 = 84.0;
    let half = (room.w - 60.0) / 2.0 - SCALE - 8.0;
    let tall = (half / trial::CURVE_RATIO).clamp(60.0, 170.0);
    let curves = s.curves.iter().enumerate().map(|(n, c)| {
        let mut numbers = vec![label(&c.name).wide()];
        for (v, (_, color)) in c.numbers.iter().zip(&s.people) {
            numbers.push(row(vec![chip(*color), label(&v.to_string())]).gap(6.0));
        }
        // the top of the scale stands beside its line
        let chart = row(vec![
            note(&c.top.to_string()).right().width(Len::Units(SCALE)),
            picture(trial::curve_pic(n), tall * trial::CURVE_RATIO, tall),
        ])
        .gap(8.0)
        .align(Align::Start, Align::Start);
        column(vec![row(numbers).gap(14.0), chart]).gap(4.0)
    });
    all.push(grid(if narrow { 340.0 } else { 420.0 }, 2, curves.collect()).gap(20.0));
    for r in &s.rows {
        all.extend(r.head.as_ref().map(|h| head(h)));
        let name = label(&r.name).lines(2).width(Len::Fill(1.0));
        let strip = wide_picture(r.pic, 20.0).width(Len::Fill(1.4));
        all.push(row(vec![name, strip, note(&r.note).right().width(Len::Fill(0.6))]).gap(16.0));
    }
    if !s.said.1.is_empty() {
        all.push(head(&s.said.0));
        all.extend(s.said.1.iter().map(|t| text(&plain(t))));
    }
    if !s.without.is_empty() {
        all.push(text(&s.without));
    }
    scroll("mind result", column(all).gap(14.0))
}

/// (the choice of an opponent begins with nobody)
#[cfg(test)]
mod tests {
    use super::*;
    use crate::trial::Against;

    #[test]
    fn names_are_shown_as_they_are() {
        assert_eq!(plain("a*b\\c"), "a\\*b\\\\c");
        assert_eq!(indented("if a then\n  b()\n\tc()\nend"), "if a then\n\u{a0}\u{a0}b()\n\u{a0}\u{a0}\u{a0}\u{a0}c()\nend");
        assert_eq!(Against::Nobody.at(), 0);
    }
}

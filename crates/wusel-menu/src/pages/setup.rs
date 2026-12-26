// SPDX-License-Identifier: GPL-3.0-or-later

//! The program puts itself on a computer: where to, with which entries, or only started; then how
//! far it is, and that it is done. The first questions follow on their own page, `welcome`. The
//! same page takes it off the computer again.
//!
//! There is little to read and one large button. Whatever has a good answer already is behind
//! "More". Only if games were found, or something from before, one more page asks what comes along.

use super::TAGS;
use crate::{
    menu::{Menu, Over, Then},
    out::{Out, SetupStep},
    words::plain,
    world::*,
};
use wusel_ui::{
    node::Sign,
    page::*,
    ui::{Event, Place, Ui, What},
};

/// What people can do, by the name of the button.
const NEW: [&str; 2] = ["setup-install", "setup-portable"];
const THERE: [&str; 3] = ["setup-update", "setup-portable", "setup-remove"];
/// Whoever only wants to have a look needs no page about it, nor whoever has it already.
const TRY: &str = "setup-start";
const OPEN: &str = "setup-open";

/// Which way is chosen, and what is shown of it.
#[derive(Default)]
pub struct At {
    way: Option<&'static str>,
    shown: Shown,
    /// What comes along was asked for this one: the ticks are for it.
    asked: Option<&'static str>,
}

#[derive(Clone, Copy, Default, PartialEq)]
enum Shown {
    #[default]
    Ways,
    /// Everything behind "More".
    More,
    /// What comes along?
    Along,
}

/// The end of a long path, which says more than its beginning.
pub(super) fn short(folder: &str) -> String {
    const MOST: usize = 26;
    if folder.chars().count() <= MOST {
        return folder.into();
    }
    let at = |n: usize| folder.rmatch_indices(['/', '\\']).nth(n).map(|(at, _)| &folder[at..]);
    let end = at(1).filter(|e| e.chars().count() < MOST).or(at(0)).unwrap_or(folder);
    format!("…{end}")
}

impl Menu {
    /// The ways and which of them is chosen.
    fn setup_ways(&self, s: &Installing) -> (&'static [&'static str], usize) {
        let ways: &[_] = if s.installed.is_some() { &THERE } else { &NEW };
        let wanted = self.at.setup.way.or(s.removing.then_some("setup-remove"));
        (ways, wanted.and_then(|w| ways.iter().position(|x| *x == w)).unwrap_or(0))
    }

    /// The games, for looks that have a place for them (the pages `files` and `welcome` follow anyway):
    /// what was found is ticked, for the others one can say where they are.
    fn setup_games(&self) -> Vec<Item> {
        let item = |t: &&str| {
            let g = self.game_files(t);
            let name = self.t(&format!("game-{t}"));
            let item = Item { badge: badge(t).into(), rank: Rank::Small, ..Item::new(self.id(&format!("setup-game:{t}")), &name) };
            match (&g.folder, &g.problem) {
                (_, Some(why)) => Item { note: self.t("files-problem").into(), help: why.as_str().into(), sign: Some(Sign::Cross), ..item },
                (Some(folder), None) => {
                    let edition = if g.edition.is_empty() { self.t("files-found") } else { g.edition.clone() };
                    Item { note: edition.into(), help: folder.display().to_string().into(), sign: Some(Sign::Check), ..item }
                }
                // (the free one is loaded by the installed program: what this one loads is lost with it)
                _ if *t == "wl" => Item { note: self.t("files-free").into(), help: self.t("setup-free").into(), sign: Some(Sign::Down), ..item },
                _ => Item { note: self.t("setup-browse").into(), help: self.t("setup-browse-desc").into(), sign: Some(Sign::Search), ..item },
            }
        };
        TAGS.iter().map(item).collect()
    }

    /// Whether there is something to say about what comes along with a new program.
    fn asks_along(s: &Installing, way: &str) -> bool {
        let portable = way == "setup-portable";
        (portable || way == "setup-install") && (s.offers(portable) || s.older(portable).is_some())
    }

    /// The settings and savegames from before: go on with them, or begin afresh.
    fn setup_keep(&self, s: &Installing, portable: bool) -> Option<Entry> {
        let old = s.older(portable)?;
        let name = self.t("setup-keep");
        let name = if old.bytes > 0 { self.tw("own-game", &[("name", &name), ("size", &self.megabytes(old.bytes))]) } else { name };
        let help = self.tw(if old.elsewhere { "setup-keep-there" } else { "setup-keep-desc" }, &[("folder", &old.folder)]);
        Some(Entry::new(self.id("setup-keep"), &name, &help, Value::Switch(!s.afresh)))
    }

    /// Before the program is put there: what comes along?
    fn setup_along(&self, s: &Installing, way: &str, folder: &str) -> (Body, Body, bool) {
        let portable = way == "setup-portable";
        let c = &s.games;
        let mut text: Vec<String> = s.failed.iter().map(|why| format!("*{}*", plain(&self.tw("setup-failed", &[("why", why)])))).collect();
        if s.offers(portable) {
            text.push(plain(&self.t(if portable { "setup-along-portable" } else { "setup-along-install" })));
        }
        let left: u64 = c.wanted().map(OwnCopy::left).sum();
        if c.looking {
            text.push(plain(&self.t("own-looking")));
        } else if let Some(free) = c.free.filter(|_| left > 0) {
            let line = self.tw(if c.is_full() { "own-no-room" } else { "own-room" }, &[("size", &self.megabytes(left)), ("free", &self.megabytes(free)), ("folder", folder)]);
            text.push(if c.is_full() { format!("*{}*", plain(&line)) } else { plain(&line) });
        }
        let row = |r: &OwnCopy| {
            let name = self.copy_name(&r.tag);
            let name = if r.bytes > 0 { self.tw("own-game", &[("name", &name), ("size", &self.megabytes(r.bytes))]) } else { name };
            Entry::new(self.id(&format!("setup-take:{}", r.tag)), &name, &self.t("setup-take-desc"), Value::Switch(r.on))
        };
        let mut rules: Vec<Entry> = self.setup_keep(s, portable).into_iter().collect();
        rules.extend(c.rows.iter().filter(|r| portable || !r.used).map(row));
        (Body::Story { title: self.t("setup-along").into(), text: text.join("\n").into(), pic: None }, Body::Options(rules.into()), c.is_full())
    }

    /// It has begun, or is done.
    fn setup_under_way(&self, s: &Installing) -> Page {
        let page = Page::new("setup", "setup", &self.t("setup"));
        let story = |title: &str, text: &str| Body::Story { title: self.t(title).into(), text: plain(&self.t(text)).into(), pic: None };
        let act = |items| Body::Items(Items::new("setup-act", items));
        let close = |rank| Item { rank, ..self.small("setup-close", "setup-close", None) };
        if let Some(done) = s.done {
            return match done {
                Settled::There => {
                    let copied: Vec<String> = s.games.rows.iter().filter(|r| r.on && r.done).map(|r| self.copy_name(&r.tag)).collect();
                    // (short: this page has more to say sometimes)
                    let mut text = plain(&match () {
                        _ if !copied.is_empty() => self.tw("setup-done-games", &[("games", &copied.join(", "))]),
                        _ if self.world.have().is_empty() => self.t("setup-done-none"),
                        _ => self.t("setup-done-text"),
                    });
                    if let (Some(got), Some(new)) = (&s.got, s.takes()) {
                        text += &format!("\n{}", plain(&self.tw("setup-done-older", &[("old", got), ("new", new)])));
                    }
                    text += &s.failed.as_ref().map(|why| format!("\n*{}*", plain(&self.tw("setup-failed", &[("why", why)])))).unwrap_or_default();
                    if let Some(why) = &s.games.failed {
                        text += &format!("\n*{}*", plain(&self.tw("setup-done-no-games", &[("why", why)])));
                    }
                    let mut all = vec![close(Rank::Small)];
                    if let Some(folder) = &s.aside {
                        // (the button shows where that is; its name is short, three have to fit beside each other)
                        let name = folder.file_name().unwrap_or(folder.as_os_str()).to_string_lossy();
                        text += &format!("\n{}", plain(&self.tw("setup-done-aside", &[("folder", &name)])));
                        all.insert(0, self.small("setup-aside", "setup-aside", None));
                    }
                    let play = self.main("setup-play", "setup-play", Some(Sign::Play));
                    let page = Page { aside: self.setup_games(), ..page };
                    page.with("story", Body::Story { title: self.t("setup-done").into(), text: text.into(), pic: None })
                        .with("act", act([play].into_iter().chain(all).collect()))
                        .first("setup-play")
                }
                Settled::Gone => page.with("story", story("setup-gone", "setup-gone-text")).with("act", act(vec![close(Rank::Main)])).first("setup-close"),
            };
        }
        let bar = |part: f32, title: &str, sign| Item { progress: Some(part), sign, locked: true, note: format!("{:.0} %", part * 100.0).into(), ..Item::new(self.id("setup-ok"), &self.t(title)) };
        if let Some((tag, part)) = &s.games.now {
            let text = plain(&self.tw("setup-now-game", &[("name", &self.copy_name(tag))]));
            let skip = Item { help: self.t("setup-skip-desc").into(), ..self.small("setup-skip", "setup-skip", None) };
            return page
                .with("story", Body::Story { title: self.t("setup-carrying").into(), text: text.into(), pic: None })
                .with("act", act(vec![bar(*part, "setup-carrying", None), skip]))
                .first("setup-ok");
        }
        let part = s.part.unwrap_or(0.0);
        let (ways, at) = self.setup_ways(s);
        let (title, now) = match () {
            _ if ways[at] == "setup-remove" => ("setup-removing", "setup-now-away"),
            _ if s.takes().is_some() && part < 0.8 => ("setup-installing", "setup-now-load"),
            _ if part < 0.12 => ("setup-installing", "setup-now-room"),
            _ if part < 0.8 => ("setup-installing", "setup-now-copy"),
            _ => ("setup-installing", "setup-now-last"),
        };
        // (the sign says that it goes)
        let sign = (ways[at] == "setup-remove").then_some(Sign::Cross);
        page.with("story", story(title, now)).with("act", act(vec![bar(part, title, sign)])).first("setup-ok")
    }

    pub(crate) fn setup(&self) -> Page {
        let none = Installing::default();
        let s = self.world.installing.as_ref().unwrap_or(&none);
        if s.part.is_some() || s.done.is_some() {
            return self.setup_under_way(s);
        }
        let (ways, at) = self.setup_ways(s);
        let old = s.installed.as_deref().unwrap_or_default();
        let folder = if ways[at] == "setup-portable" { &s.portable } else { &s.folder };
        let new = s.takes().unwrap_or(&self.world.version);
        let with = [("old", old), ("new", new), ("folder", folder.as_str())];

        // (the very same version once more: that puts right what is missing)
        let again = |way: &str| way == "setup-update" && old == new;
        // (an old setup that somebody has kept, and no net)
        let back = !old.is_empty() && super::newest::after(old, new);
        let name = |way: &str| match way {
            "setup-update" if again(way) => self.t("setup-again"),
            "setup-update" if back => self.tw("setup-older", &with),
            _ => self.t(way),
        };

        let of = |way: &str, part: &str| self.tw(&if back && (way, part) == ("setup-update", "desc") { "setup-older-desc".into() } else { format!("{way}-{part}") }, &with);

        let failed = s.failed.as_ref().map(|why| format!("*{}*\n", plain(&self.tw("setup-failed", &[("why", why)])))).unwrap_or_default();
        let ok = Item { name: of(ways[at], "ok").into(), sign: Some(Sign::Check), ..self.main("setup-ok", "setup-install-ok", None) };
        let act = Body::Items(Items::new("setup-act", vec![ok]));
        let more = |key: &str, sign| self.small("setup-more", key, Some(sign));
        let small = |items| Body::Items(Items::new("setup-more", items));
        let page = Page::new("setup", "setup", &self.t("setup")).first("setup-ok");
        if self.at.setup.shown == Shown::Along && Self::asks_along(s, ways[at]) {
            let (story, rules, full) = self.setup_along(s, ways[at], folder);
            let ok = Item { name: of(ways[at], "ok").into(), locked: full, ..self.main("setup-ok", "setup-install-ok", Some(Sign::Check)) };
            return page
                .with("story", story)
                .with("rules", rules)
                .with("act", Body::Items(Items::new("setup-act", vec![ok])))
                .with("more", small(vec![more("setup-less", Sign::Left)]))
                .with("help", Body::Explain(2));
        }
        if self.at.setup.shown == Shown::More {
            let story = Body::Story { title: name(ways[at]).into(), text: format!("{failed}{}", plain(&of(ways[at], "desc"))).into(), pic: None };
            return page
                .with("story", story)
                .with("rules", Body::Options(self.setup_rules(s, ways[at], folder)))
                .with("act", act)
                .with("more", small(vec![more("setup-less", Sign::Left)]))
                .with("help", Body::Explain(2));
        }

        let item = |(n, way): (usize, &&str)| {
            let item = Item::new(self.id(way), &name(way));
            Item { help: of(way, "desc").into(), note: of(if again(way) { "setup-remove" } else { way }, "note").into(), first: n == at, ..item }
        };
        let items = Items { chosen: Some(at), ..Items::new("setup-ways", ways.iter().enumerate().map(item).collect()) };
        let title = if s.installed.is_some() { "setup-there" } else { "setup-how" };
        let hello = match () {
            _ if back => self.tw("setup-is-newer", &with),
            _ if s.installed.is_some() => String::new(),
            _ if s.passing => self.t("setup-passing"),
            _ => self.t("setup-text"),
        };
        let newer = s.takes().map(|_| self.tw("setup-newer", &[("own", &self.world.version), ("new", new)]));
        let hello = [Some(hello).filter(|h| !h.is_empty()), newer].into_iter().flatten().collect::<Vec<_>>().join("\n");
        let page = Page { aside: self.setup_games(), ..page };
        let only = if s.installed.is_some() { OPEN } else { TRY };
        let only = Item { help: self.t(&format!("{only}-desc")).into(), ..self.small(only, only, Some(Sign::Play)) };
        page.with("story", Body::Story { title: self.t(title).into(), text: format!("{failed}{}", plain(&hello)).into(), pic: None })
            .with("main", Body::Items(items))
            .with("act", act)
            .with("more", small(vec![more("setup-more", Sign::Gear), only]))
            .with("help", Body::Explain(2))
    }

    /// What nobody has to decide: the folder, the entries, the language.
    fn setup_rules(&self, s: &Installing, way: &str, folder: &str) -> std::rc::Rc<[Entry]> {
        let with = [("folder", folder)];
        let entry = |name: &str, value| Entry::new(self.id(name), &self.t(name), &self.tw(&format!("{name}-desc"), &with), value);
        let mut rules = Vec::new();
        if ["setup-install", "setup-portable"].contains(&way) {
            // (the whole of it is in the explanation)
            rules.push(entry("setup-folder", Value::Press(short(folder).into())));
        }
        if let Some((new, size)) = s.newest.as_ref().filter(|_| way != "setup-remove") {
            let help = self.tw("setup-newest-desc", &[("new", new), ("size", &self.megabytes(*size)), ("own", &self.world.version)]);
            rules.push(Entry::new(self.id("setup-newest"), &self.t("setup-newest"), &help, Value::Switch(!s.keeps_own)));
        }
        if way == "setup-install" {
            rules.extend(s.in_menu.map(|on| entry("setup-in-menu", Value::Switch(on))));
            rules.extend(s.on_desktop.map(|on| entry("setup-on-desktop", Value::Switch(on))));
        }
        // (a new one asks about it, on a page of its own)
        rules.extend(self.setup_keep(s, false).filter(|_| way == "setup-update"));
        let language = self.world.options.iter().find(|o| o.key == "language");
        rules.extend(language.map(|o| self.option_entry(o, self.option_value(o))));
        rules.into()
    }

    /// Whoever wants everything in one folder wants the games there, too; for an installation they
    /// are only offered. What somebody has ticked stays so.
    fn ask_along(&mut self, way: &'static str) {
        self.at.setup.shown = Shown::Along;
        let portable = way == "setup-portable";
        let Some(s) = self.world.installing.as_mut() else { return };
        s.games.free = s.room[usize::from(portable)];
        // (they are looked for beside the first page)
        if !s.games.rows.is_empty() && self.at.setup.asked.replace(way) != Some(way) {
            s.games.rows.iter_mut().for_each(|r| (r.on, r.done) = (portable, r.used && !portable));
            // (the graphics of the community are larger than all the games together)
            if s.games.is_full() {
                s.games.rows.iter_mut().filter(|r| r.tag == "hd").for_each(|r| r.on = false);
            }
        }
    }

    pub(crate) fn on_setup(&mut self, ui: &mut Ui, e: &Event, name: &str) {
        let press = e.what == What::Press;
        if press && name == "setup-skip" {
            return self.out(Out::Installing(SetupStep::Skip));
        }
        let Some(s) = self.world.installing.clone().filter(|s| s.part.is_none()) else { return };
        if let (true, Some(tag)) = (press, name.strip_prefix("setup-game:")) {
            return match () {
                _ if tag == "wl" && self.game_files(tag).folder.is_none() => {}
                _ if self.world.can.folders => self.out(Out::ChooseFolder(tag.into())),
                _ => self.type_folder(ui, tag),
            };
        }
        if let Some(done) = s.done {
            return match name {
                "setup-play" if press && done == Settled::There => self.out(Out::Installing(SetupStep::Play)),
                "setup-close" if press => self.out(Out::Installing(SetupStep::Close)),
                "setup-aside" if press => s.aside.into_iter().for_each(|f| self.out(Out::ShowFolder(f))),
                _ => {}
            };
        }
        let (ways, at) = self.setup_ways(&s);
        if let (true, Some(way)) = (press, ways.iter().find(|w| **w == name)) {
            self.at.setup.way = Some(way);
            return;
        }
        let portable = ways[at] == "setup-portable";
        let step = match (&e.what, name) {
            (What::Press, "setup-more") => {
                self.at.setup.shown = if self.at.setup.shown == Shown::Ways { Shown::More } else { Shown::Ways };
                return;
            }
            (What::Switch(on), "setup-keep") => {
                return self.world.installing.iter_mut().for_each(|s| s.afresh = !on);
            }
            (What::Switch(on), _) if name.starts_with("setup-take:") => {
                let rows = self.world.installing.iter_mut().flat_map(|s| &mut s.games.rows);
                // (the graphics are nothing without their game)
                let with = |tag: &str| if *on { ("hd", "s4") == (&name[11..], tag) } else { ("s4", "hd") == (&name[11..], tag) };
                return rows.filter(|r| name[11..] == r.tag || with(&r.tag)).for_each(|r| r.on = *on);
            }
            (What::Press, "setup-folder") => SetupStep::Choose { portable },
            (What::Press, TRY) => SetupStep::Start,
            (What::Press, OPEN) => SetupStep::Open,
            (What::Switch(on), "setup-newest") => {
                return self.world.installing.iter_mut().for_each(|s| s.keeps_own = !on);
            }
            (What::Switch(on), "setup-in-menu" | "setup-on-desktop") => {
                let of = self.world.installing.as_mut().map(|s| if name == "setup-in-menu" { &mut s.in_menu } else { &mut s.on_desktop });
                return of.into_iter().for_each(|v| *v = Some(*on));
            }
            (What::Press, "setup-ok") => match ways[at] {
                "setup-remove" => {
                    let q = self.question("setup-remove-ask", "setup-remove-text", &["no", "setup-remove-all", "setup-remove-program"]);
                    return self.over(ui, None, Place::Center, Over::Ask(q, Then::Remove));
                }
                way if self.at.setup.shown != Shown::Along && Self::asks_along(&s, way) => return self.ask_along(way),
                _ => SetupStep::Install { portable },
            },
            _ => return self.on_options(ui, e, name),
        };
        self.out(Out::Installing(step));
    }
}

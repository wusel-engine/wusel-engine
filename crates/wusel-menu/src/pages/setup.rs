// SPDX-License-Identifier: GPL-3.0-or-later

//! The program puts itself on a computer: where to and with which entries; then how far it is, and that it is done. The
//! first questions follow on their own page, `welcome`, and the games are copied when their menus open for the first time.
//! The same page takes it off the computer again.
//!
//! There is little to read and one large button. Whatever has a good answer already is behind "More".

use crate::{
    menu::{Menu, Over, Question, Then},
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
const NEW: [&str; 1] = ["setup-install"];
const THERE: [&str; 2] = ["setup-update", "setup-remove"];
/// Whoever has it already may only want to play.
const OPEN: &str = "setup-open";

/// Which way is chosen, and what is shown of it.
#[derive(Default)]
pub struct At {
    way: Option<&'static str>,
    shown: Shown,
}

#[derive(Clone, Copy, Default, PartialEq)]
enum Shown {
    #[default]
    Ways,
    /// Everything behind "More".
    More,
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
        let item = |t: &str| {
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
                _ if t == "wl" => Item { note: self.t("files-free").into(), help: self.t("setup-free").into(), sign: Some(Sign::Down), ..item },
                _ => Item { note: self.t("setup-browse").into(), help: self.t("setup-browse-desc").into(), sign: Some(Sign::Search), ..item },
            }
        };
        self.tags().map(item).collect()
    }

    /// The settings and savegames from before: go on with them, or begin afresh.
    fn setup_keep(&self, s: &Installing) -> Option<Entry> {
        let old = s.before.as_ref()?;
        let name = self.t("setup-keep");
        let name = if old.bytes > 0 { self.tw("own-game", &[("name", &name), ("size", &self.megabytes(old.bytes))]) } else { name };
        let help = self.tw("setup-keep-desc", &[("folder", &old.folder)]);
        Some(Entry::new(self.id("setup-keep"), &name, &help, Value::Switch(!s.afresh)))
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
                    // (short: this page has more to say sometimes)
                    let mut text = plain(&match () {
                        _ if self.world.have().is_empty() => self.t("setup-done-none"),
                        _ => self.t("setup-done-text"),
                    });
                    if let (Some(got), Some(new)) = (&s.got, s.takes()) {
                        text += &format!("\n{}", plain(&self.tw("setup-done-older", &[("old", got), ("new", new)])));
                    }
                    text += &s.failed.as_ref().map(|why| format!("\n*{}*", plain(&self.tw("setup-failed", &[("why", why)])))).unwrap_or_default();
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
        let folder = &s.folder;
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
        // (what goes with it is said on a page of its own, and that is where its button is)
        let removes = ways[at] == "setup-remove";
        let ok = if removes && self.at.setup.shown == Shown::More { "setup-remove-now".to_owned() } else { format!("{}-ok", ways[at]) };
        let ok = Item { name: self.tw(&ok, &with).into(), sign: Some(if removes { Sign::Cross } else { Sign::Check }), ..self.main("setup-ok", "setup-install-ok", None) };
        let act = Body::Items(Items::new("setup-act", vec![ok]));
        let more = |key: &str, sign| self.small("setup-more", key, Some(sign));
        let small = |items| Body::Items(Items::new("setup-more", items));
        let page = Page::new("setup", "setup", &self.t("setup")).first("setup-ok");
        if self.at.setup.shown == Shown::More {
            let (title, text) = if removes { (self.t("setup-remove-ask"), self.setup_goes(s)) } else { (name(ways[at]), of(ways[at], "desc")) };
            let story = Body::Story { title: title.into(), text: format!("{failed}{}", plain(&text)).into(), pic: None };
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
        let open = s.installed.is_some().then(|| Item { help: self.t(&format!("{OPEN}-desc")).into(), ..self.small(OPEN, OPEN, Some(Sign::Play)) });
        page.with("story", Body::Story { title: self.t(title).into(), text: format!("{failed}{}", plain(&hello)).into(), pic: None })
            .with("main", Body::Items(items))
            .with("act", act)
            .with("more", small([more("setup-more", Sign::Gear)].into_iter().chain(open).collect()))
            .with("help", Body::Explain(2))
    }

    /// What goes in any case, and what stays.
    fn setup_goes(&self, s: &Installing) -> String {
        let size = self.megabytes(s.program);
        self.tw("setup-remove-text", &[("folder", &s.folder), ("size", &size)])
    }

    /// What goes only if somebody says so.
    fn setup_stays(&self, s: &Installing) -> Vec<Entry> {
        let mut all = vec![Entry::new(self.id("setup-stay-settings"), &self.t("setup-keep"), &self.t("setup-stay-settings-desc"), Value::Switch(!s.drops_settings))];
        if s.copies > 0 {
            let name = self.tw("own-game", &[("name", &self.t("setup-stay-copies")), ("size", &self.megabytes(s.copies))]);
            let entry = Entry::new(self.id("setup-stay-copies"), &name, &self.t("setup-stay-copies-desc"), Value::Switch(!s.drops_copies));
            let only = Some(s.only.join(", ")).filter(|o| !o.is_empty()).map(|o| self.tw("setup-stay-only", &[("games", &o)]));
            all.push(Entry { note: only.unwrap_or_default().into(), ..entry });
        }
        all
    }

    /// It goes. Of what cannot be had again one is asked once more.
    fn setup_remove(&mut self, ui: &mut Ui, s: &Installing) {
        let (settings, copies) = (s.drops_settings, s.drops_copies && s.copies > 0);
        let out = Out::Installing(SetupStep::Remove { settings, copies });
        let what = match (settings, copies) {
            (false, false) => return self.out(out),
            (true, false) => self.t("setup-goes-settings"),
            (false, true) => self.tw("setup-goes-copies", &[("size", &self.megabytes(s.copies))]),
            (true, true) => format!("{}\n{}", self.t("setup-goes-settings"), self.tw("setup-goes-copies", &[("size", &self.megabytes(s.copies))])),
        };
        let q = Question { text: what, ..self.question("setup-goes-ask", "", &["setup-goes-no", "setup-goes-yes"]) };
        self.over(ui, None, Place::Center, Over::Ask(q, Then::Do(vec![out])));
    }

    /// What nobody has to decide: the folder, the entries, the language.
    fn setup_rules(&self, s: &Installing, way: &str, folder: &str) -> std::rc::Rc<[Entry]> {
        let with = [("folder", folder)];
        let entry = |name: &str, value| Entry::new(self.id(name), &self.t(name), &self.tw(&format!("{name}-desc"), &with), value);
        let mut rules = Vec::new();
        if way == "setup-remove" {
            rules.extend(self.setup_stays(s));
        }
        if way == "setup-install" {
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
        rules.extend(self.setup_keep(s).filter(|_| way != "setup-remove"));
        let language = self.world.options.iter().find(|o| o.key == "language");
        rules.extend(language.filter(|_| way != "setup-remove").map(|o| self.option_entry(o, self.option_value(o))));
        rules.into()
    }

    pub(crate) fn on_setup(&mut self, ui: &mut Ui, e: &Event, name: &str) {
        let press = e.what == What::Press;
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
        // (where there is only one way there is nothing to choose: its large card is the button)
        let name = if ways == [name] { "setup-ok" } else { name };
        if let (true, Some(way)) = (press, ways.iter().find(|w| **w == name)) {
            self.at.setup.way = Some(way);
            return;
        }
        let step = match (&e.what, name) {
            (What::Press, "setup-more") => {
                self.at.setup.shown = if self.at.setup.shown == Shown::Ways { Shown::More } else { Shown::Ways };
                return;
            }
            (What::Switch(on), "setup-keep") => {
                return self.world.installing.iter_mut().for_each(|s| s.afresh = !on);
            }
            (What::Switch(on), "setup-stay-settings" | "setup-stay-copies") => {
                let of = self.world.installing.as_mut().map(|s| if name == "setup-stay-settings" { &mut s.drops_settings } else { &mut s.drops_copies });
                return of.into_iter().for_each(|v| *v = !on);
            }
            (What::Press, "setup-folder") => SetupStep::Choose,
            (What::Press, OPEN) => SetupStep::Open,
            (What::Switch(on), "setup-newest") => {
                return self.world.installing.iter_mut().for_each(|s| s.keeps_own = !on);
            }
            (What::Switch(on), "setup-in-menu" | "setup-on-desktop") => {
                let of = self.world.installing.as_mut().map(|s| if name == "setup-in-menu" { &mut s.in_menu } else { &mut s.on_desktop });
                return of.into_iter().for_each(|v| *v = Some(*on));
            }
            (What::Press, "setup-ok") => match ways[at] {
                "setup-remove" if self.at.setup.shown == Shown::Ways => {
                    self.at.setup.shown = Shown::More;
                    return;
                }
                "setup-remove" => return self.setup_remove(ui, &s),
                "setup-install" if s.shorter.is_some() => {
                    let near = s.shorter.unwrap_or_default();
                    let text = format!("{}\n\n{}", self.tw("setup-deep-text", &[("folder", &s.folder)]), self.tw("setup-deep-near", &[("near", &near)]));
                    let q = Question { text, ..self.question("setup-deep", "", &["setup-deep-other", "setup-deep-take"]) };
                    return self.over(ui, None, Place::Center, Over::Ask(q, Then::Shorter(near)));
                }
                _ => SetupStep::Install,
            },
            _ => return self.on_options(ui, e, name),
        };
        self.out(Out::Installing(step));
    }
}

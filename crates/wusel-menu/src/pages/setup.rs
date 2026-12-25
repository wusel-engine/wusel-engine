// SPDX-License-Identifier: GPL-3.0-or-later

//! The program puts itself on a computer: where to, with which entries, or only started; then how
//! far it is, and that it is done. The first questions follow on their own page, `welcome`. The
//! same page takes it off the computer again.
//!
//! There is little to read and one large button. Whatever has a good answer already is behind
//! "More".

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
const NEW: [&str; 3] = ["setup-install", "setup-portable", "setup-start"];
const THERE: [&str; 3] = ["setup-update", "setup-remove", "setup-start"];

/// Which way is chosen, and whether everything behind "More" is shown.
#[derive(Default)]
pub struct At(Option<usize>, bool);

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
    fn setup_ways(&self, s: &Installing) -> (&'static [&'static str; 3], usize) {
        let ways = if s.installed.is_some() { &THERE } else { &NEW };
        (ways, self.at.setup.0.unwrap_or((s.removing && s.installed.is_some()) as usize).min(2))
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

    /// It has begun, or is done.
    fn setup_under_way(&self, s: &Installing) -> Page {
        let page = Page::new("setup", "setup", &self.t("setup"));
        let story = |title: &str, text: &str| Body::Story { title: self.t(title).into(), text: plain(&self.t(text)).into(), pic: None };
        let act = |items| Body::Items(Items::new("setup-act", items));
        let close = |rank| Item { rank, ..self.small("setup-close", "setup-close", None) };
        if let Some(done) = s.done {
            return match done {
                Settled::There => {
                    let mut text = plain(&self.t(if self.world.have().is_empty() { "setup-done-none" } else { "setup-done-text" }));
                    text += &s.failed.as_ref().map(|why| format!("\n*{}*", plain(&self.tw("setup-failed", &[("why", why)])))).unwrap_or_default();
                    let play = self.main("setup-play", "setup-play", Some(Sign::Play));
                    let page = Page { aside: self.setup_games(), ..page };
                    page.with("story", Body::Story { title: self.t("setup-done").into(), text: text.into(), pic: None })
                        .with("act", act(vec![play, close(Rank::Small)]))
                        .first("setup-play")
                }
                Settled::Gone => page.with("story", story("setup-gone", "setup-gone-text")).with("act", act(vec![close(Rank::Main)])).first("setup-close"),
            };
        }
        let part = s.part.unwrap_or(0.0);
        let (ways, at) = self.setup_ways(s);
        let (title, now) = match () {
            _ if ways[at] == "setup-remove" => ("setup-removing", "setup-now-away"),
            _ if part < 0.12 => ("setup-installing", "setup-now-room"),
            _ if part < 0.8 => ("setup-installing", "setup-now-copy"),
            _ => ("setup-installing", "setup-now-last"),
        };
        // (the sign says that it goes)
        let sign = (ways[at] == "setup-remove").then_some(Sign::Cross);
        let bar = Item { progress: Some(part), sign, locked: true, note: format!("{:.0} %", part * 100.0).into(), ..Item::new(self.id("setup-ok"), &self.t(title)) };
        page.with("story", story(title, now)).with("act", act(vec![bar])).first("setup-ok")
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
        let with = [("old", old), ("new", self.world.version.as_str()), ("folder", folder.as_str())];
        let of = |way: &str, part: &str| self.tw(&format!("{way}-{part}"), &with);

        // (the very same version once more: that puts right what is missing)
        let again = |way: &str| way == "setup-update" && old == self.world.version;
        let name = |way: &str| self.t(if again(way) { "setup-again" } else { way });

        let failed = s.failed.as_ref().map(|why| format!("*{}*\n\n", plain(&self.tw("setup-failed", &[("why", why)])))).unwrap_or_default();
        let ok = Item { name: of(ways[at], "ok").into(), sign: Some(Sign::Check), ..self.main("setup-ok", "setup-start-ok", None) };
        let act = Body::Items(Items::new("setup-act", vec![ok]));
        let more = |key: &str, sign| Body::Items(Items::new("setup-more", vec![self.small("setup-more", key, Some(sign))]));
        let page = Page::new("setup", "setup", &self.t("setup")).first("setup-ok");
        if self.at.setup.1 {
            let story = Body::Story { title: name(ways[at]).into(), text: format!("{failed}{}", plain(&of(ways[at], "desc"))).into(), pic: None };
            return page
                .with("story", story)
                .with("rules", Body::Options(self.setup_rules(s, ways[at], folder)))
                .with("act", act)
                .with("more", more("setup-less", Sign::Left))
                .with("help", Body::Explain(2));
        }

        let item = |(n, way): (usize, &&str)| {
            let item = Item::new(self.id(way), &name(way));
            Item { help: of(way, "desc").into(), note: of(if again(way) { "setup-remove" } else { way }, "note").into(), first: n == at, ..item }
        };
        let items = Items { chosen: Some(at), ..Items::new("setup-ways", ways.iter().enumerate().map(item).collect()) };
        let title = if s.installed.is_some() { "setup-there" } else { "setup-how" };
        let hello = match () {
            _ if s.installed.is_some() => String::new(),
            _ if s.passing => self.t("setup-passing"),
            _ => self.t("setup-text"),
        };
        let page = Page { aside: self.setup_games(), ..page };
        page.with("story", Body::Story { title: self.t(title).into(), text: format!("{failed}{}", plain(&hello)).into(), pic: None })
            .with("main", Body::Items(items))
            .with("act", act)
            .with("more", more("setup-more", Sign::Gear))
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
        if way == "setup-install" {
            rules.extend(s.in_menu.map(|on| entry("setup-in-menu", Value::Switch(on))));
            rules.extend(s.on_desktop.map(|on| entry("setup-on-desktop", Value::Switch(on))));
        }
        let language = self.world.options.iter().find(|o| o.key == "language");
        rules.extend(language.map(|o| self.option_entry(o, self.option_value(o))));
        rules.into()
    }

    pub(crate) fn on_setup(&mut self, ui: &mut Ui, e: &Event, name: &str) {
        let Some(s) = self.world.installing.clone().filter(|s| s.part.is_none()) else { return };
        let press = e.what == What::Press;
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
                _ => {}
            };
        }
        let (ways, at) = self.setup_ways(&s);
        if let (true, Some(n)) = (press, ways.iter().position(|w| *w == name)) {
            self.at.setup.0 = Some(n);
            return;
        }
        let portable = ways[at] == "setup-portable";
        let step = match (&e.what, name) {
            (What::Press, "setup-more") => {
                self.at.setup.1 ^= true;
                return;
            }
            (What::Press, "setup-folder") => SetupStep::Choose { portable },
            (What::Switch(on), "setup-in-menu" | "setup-on-desktop") => {
                let of = self.world.installing.as_mut().map(|s| if name == "setup-in-menu" { &mut s.in_menu } else { &mut s.on_desktop });
                return of.into_iter().for_each(|v| *v = Some(*on));
            }
            (What::Press, "setup-ok") => match ways[at] {
                "setup-remove" => {
                    let q = self.question("setup-remove-ask", "setup-remove-text", &["no", "setup-remove-all", "setup-remove-program"]);
                    return self.over(ui, None, Place::Center, Over::Ask(q, Then::Remove));
                }
                "setup-start" => SetupStep::Start,
                _ => SetupStep::Install { portable },
            },
            _ => return self.on_options(ui, e, name),
        };
        self.out(Out::Installing(step));
    }
}

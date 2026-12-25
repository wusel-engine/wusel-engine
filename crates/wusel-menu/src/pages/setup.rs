// SPDX-License-Identifier: GPL-3.0-or-later

//! The program puts itself on a computer: where to, with which entries, or only started. The
//! games and the first questions follow on their own pages, `files` and `welcome`. The same
//! page takes it off the computer again.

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

#[derive(Default)]
pub struct At(Option<usize>);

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

    pub(crate) fn setup(&self) -> Page {
        let none = Installing::default();
        let s = self.world.installing.as_ref().unwrap_or(&none);
        let (ways, at) = self.setup_ways(s);
        let old = s.installed.as_deref().unwrap_or_default();
        let folder = if ways[at] == "setup-portable" { &s.portable } else { &s.folder };
        let with = [("old", old), ("new", self.world.version.as_str()), ("folder", folder.as_str())];
        let of = |way: &str, part: &str| self.tw(&format!("{way}-{part}"), &with);
        let item = |(n, way): (usize, &&str)| {
            let item = Item::new(self.id(way), &self.t(way));
            Item { help: of(way, "desc").into(), note: of(way, "note").into(), first: n == at, ..item }
        };
        let items = Items { chosen: Some(at), ..Items::new("setup-ways", ways.iter().enumerate().map(item).collect()) };

        let title = if s.installed.is_some() { "setup-there" } else { "setup-how" };
        let mut text = match &s.failed {
            Some(why) => format!("*{}*\n\n", plain(&self.tw("setup-failed", &[("why", why)]))),
            None => String::new(),
        };
        text += &plain(&of(ways[at], "desc"));
        if s.installed.is_none() {
            text += &format!("\n\n{}", plain(&self.t(if s.passing { "setup-passing" } else { "setup-text" })));
        }

        let entry = |name: &str, value| Entry { off: s.part.is_some(), ..Entry::new(self.id(name), &self.t(name), &of(name, "desc"), value) };
        let language = self.world.options.iter().find(|o| o.key == "language");
        let mut rules: Vec<Entry> = language.map(|o| self.option_entry(o, self.option_value(o))).into_iter().collect();
        if ["setup-install", "setup-portable"].contains(&ways[at]) {
            // (the whole of it is in the explanation)
            rules.push(entry("setup-folder", Value::Press(short(folder).into())));
        }
        if ways[at] == "setup-install" {
            rules.extend(s.in_menu.map(|on| entry("setup-in-menu", Value::Switch(on))));
            rules.extend(s.on_desktop.map(|on| entry("setup-on-desktop", Value::Switch(on))));
        }
        let ok = Item { progress: s.part, sign: Some(Sign::Check), ..self.main("setup-ok", &format!("{}-ok", ways[at]), None) };
        Page::new("setup", "setup", &self.t("setup"))
            .with("main", Body::Items(items))
            .with("story", Body::Story { title: self.t(title).into(), text: text.into(), pic: None })
            .with("rules", Body::Options(rules.into()))
            .with("act", Body::Items(Items::new("setup-act", vec![ok])))
            .with("help", Body::Explain(3))
            .first("setup-ok")
    }

    pub(crate) fn on_setup(&mut self, ui: &mut Ui, e: &Event, name: &str) {
        let Some(s) = self.world.installing.clone().filter(|s| s.part.is_none()) else { return };
        let (ways, at) = self.setup_ways(&s);
        if let (What::Press, Some(n)) = (&e.what, ways.iter().position(|w| *w == name)) {
            self.at.setup.0 = Some(n);
            return;
        }
        let portable = ways[at] == "setup-portable";
        let step = match (&e.what, name) {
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

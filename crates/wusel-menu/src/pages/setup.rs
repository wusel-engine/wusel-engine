// SPDX-License-Identifier: GPL-3.0-or-later

//! The program puts itself on a computer: where to and with which entries; then how far it is, and that it is done. The
//! games follow on their own page ([`bought`](super::bought)), in the installed program. The same page takes it off the
//! computer again. ([`before`](crate::before) has its layout.)
//!
//! Everything that can be decided is a line with a good answer already, and there is one large button.

use crate::{
    menu::{Menu, Over, Question, Then},
    out::{Out, SetupStep},
    words::plain,
    world::*,
};
use wusel_match::GameId;
use wusel_ui::{
    node::Sign,
    page::*,
    ui::{Event, Place, Ui, What},
};

/// What the large button does.
#[derive(Clone, Copy, PartialEq)]
enum Way {
    Install,
    Update,
    Remove,
}

/// What somebody has chosen here.
#[derive(Default)]
pub struct At {
    /// They want to remove it, and read what goes.
    removes: bool,
    /// They wanted to start what is there, and it did not work.
    opened: bool,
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

/// How far the work has to be (0 to 1) for each of the lines but the last: with a version that is loaded, and without one.
const LOADS: [f32; 3] = [0.8, 0.9, 1.0];
const COPIES: [f32; 3] = [0.0, 0.8, 1.0];

impl Menu {
    fn setup_way(&self, s: &Installing) -> Way {
        match s.installed {
            Some(_) if self.at.setup.removes || s.removing => Way::Remove,
            Some(_) => Way::Update,
            None => Way::Install,
        }
    }

    /// A line that says how it is with something.
    pub(crate) fn state_line(&self, id: &str, name: &str, state: &str, sign: Option<Sign>) -> Item {
        Item { note: state.into(), sign, ..Item::new(self.id(id), name) }
    }

    /// "Step 2 of 3"
    pub(crate) fn step(&self, n: u8) -> String {
        self.tw("step", &[("n", &n.to_string())])
    }

    fn setup_story(&self, parts: Vec<String>) -> Body {
        let text = parts.iter().filter(|p| !p.is_empty()).map(|p| plain(p)).collect::<Vec<_>>().join("\n\n");
        Body::Story { title: "".into(), text: text.into(), pic: None }
    }

    /// The settings and savegames from before: go on with them, or begin afresh.
    fn setup_keep(&self, s: &Installing) -> Option<Entry> {
        let old = s.before.as_ref()?;
        let help = self.tw("setup-keep-desc", &[("folder", &old.folder)]);
        let help = if old.bytes > 0 { format!("{} {help}", self.megabytes(old.bytes)) } else { help };
        Some(Entry::new(self.id("setup-keep"), &self.t("setup-keep"), &help, Value::Switch(!s.afresh)))
    }

    /// It has begun: what is done already, and what comes.
    fn setup_under_way(&self, s: &Installing, part: f32) -> Page {
        let bar = |says: &str| Item { progress: Some(part), locked: true, rank: Rank::Main, ..Item::new(self.id("setup-ok"), says) };
        let act = |i: Item| Body::Items(Items::new("setup-act", vec![i]));
        if self.setup_way(s) == Way::Remove {
            let line = self.state_line("setup-row:program", &self.t("setup-row-program"), &self.t("setup-runs"), None);
            return self
                .setup_titled("setup-removing")
                .with("rows", Body::Items(Items::new("setup-rows", vec![line])))
                .with("story", self.setup_story(vec![self.t("setup-now")]))
                .with("act", act(bar(&self.t("setup-removing"))));
        }
        let ends = if s.takes().is_some() { LOADS } else { COPIES };
        let now = ends.iter().filter(|e| part >= **e).count();
        let state = |n: usize| match () {
            _ if n < now => (String::new(), Some(Sign::Check)),
            _ if n == now => (self.t("setup-runs"), None),
            _ => (self.t("setup-soon"), None),
        };
        let row = |(n, key): (usize, &str)| {
            let (state, sign) = state(n);
            self.state_line(&format!("setup-row:{key}"), &self.t(&format!("setup-row-{key}")), &state, sign)
        };
        let rows = ["newest", "folder", "entries", "games"].into_iter().enumerate().map(row).collect();
        self.setup_titled("setup")
            .with("rows", Body::Items(Items::new("setup-rows", rows)))
            .with("story", self.setup_story(vec![self.t("setup-now")]))
            .with("act", act(bar(&self.tw("setup-installing", &[("part", &format!("{:.0}", part * 100.0))]))))
            .note(&self.step(1))
    }

    /// It is there, and the games come next.
    fn setup_done(&self, s: &Installing) -> Page {
        let done = |key: &str, state: &str| self.state_line(&format!("setup-row:{key}"), &self.t(&format!("setup-row-{key}")), state, Some(Sign::Check));
        let have = self.world.have();
        let (all, found) = (4, have.iter().filter(|g| **g != GameId::Wl).count());
        let games = match found {
            0 => self.state_line("setup-row:games", &self.t("setup-row-games"), &self.t("setup-none"), None),
            n => done("games", &self.tw("setup-found", &[("n", &n.to_string()), ("all", &all.to_string())])),
        };
        let version = s.got.as_deref().or(s.takes()).unwrap_or(&self.world.version);
        let rows = vec![done("newest", &self.tw("version", &[("version", version)])), done("folder", ""), done("entries", ""), games];
        let mut text = vec![self.t("setup-done-text")];
        if let (Some(got), Some(new)) = (&s.got, s.takes()) {
            text.push(self.tw("setup-done-older", &[("old", got), ("new", new)]));
        }
        text.extend(s.failed.as_ref().map(|why| self.tw("setup-failed", &[("why", why)])));
        let mut act = vec![self.small("setup-close", "setup-close", None)];
        if let Some(folder) = &s.aside {
            // (the button shows where that is)
            let name = folder.file_name().unwrap_or(folder.as_os_str()).to_string_lossy();
            text.push(self.tw("setup-done-aside", &[("folder", &name)]));
            act.insert(0, self.small("setup-aside", "setup-aside", None));
        }
        act.push(self.main("setup-play", "setup-play", None));
        self.setup_titled("setup-done")
            .with("rows", Body::Items(Items::new("setup-rows", rows)))
            .with("story", self.setup_story(text))
            .with("act", Body::Items(Items::new("setup-act", act)))
            .note(&self.step(1))
            .first("setup-play")
    }

    /// It is gone, and what of it is still there.
    fn setup_gone(&self, s: &Installing) -> Page {
        let row = |key: &str, state: &str| self.state_line(&format!("setup-row:{key}"), &self.t(&format!("setup-row-{key}")), &self.t(state), Some(Sign::Check));
        let settings = if s.drops_settings { "setup-away" } else { "setup-kept" };
        let mut rows = vec![row("program", "setup-away"), row("settings", settings)];
        if s.copies > 0 {
            rows.push(row("copies", if s.drops_copies { "setup-away" } else { "setup-kept" }));
        }
        rows.push(row("originals", "setup-same"));
        self.setup_titled("setup-gone")
            .with("rows", Body::Items(Items::new("setup-rows", rows)))
            .with("story", self.setup_story(vec![self.t("setup-gone-text")]))
            .with("act", Body::Items(Items::new("setup-act", vec![self.main("setup-close", "setup-close", None)])))
            .first("setup-close")
    }

    /// What did not work, and what can be done about it.
    fn setup_failed(&self, s: &Installing, why: &str) -> Page {
        let mut page = self.setup_titled("setup-wrong");
        if let Some(free) = s.full {
            let line = self.state_line("setup-row:free", &self.t("setup-row-free"), &self.megabytes(free), Some(Sign::Cross));
            page = page.with("rows", Body::Items(Items::new("setup-rows", vec![line])));
        }
        if self.setup_way(s) == Way::Install {
            page = page.with("set", Body::Options(vec![self.setup_folder_line(s)].into()));
        }
        let act = vec![self.small("setup-less", "cancel", None), self.main("setup-ok", "setup-once-more", None)];
        let why = if s.full.is_some() { self.t("setup-no-room") } else { why.into() };
        page.with("story", self.setup_story(vec![why])).with("act", Body::Items(Items::new("setup-act", act))).first("setup-ok")
    }

    fn setup_titled(&self, title: &str) -> Page {
        Page::new("setup", "setup", &self.t(title))
    }

    fn setup_folder_line(&self, s: &Installing) -> Entry {
        let help = self.tw("setup-folder-desc", &[("folder", &s.folder)]);
        Entry { note: short(&s.folder).into(), ..Entry::new(self.id("setup-folder"), &self.t("setup-folder"), &help, Value::Press(self.t("setup-deep-other").into())) }
    }

    /// What can be set: the language, the folder, the entries.
    fn setup_set(&self, s: &Installing, way: Way) -> Vec<Entry> {
        let switch = |name: &str, on: bool| Entry::new(self.id(name), &self.t(name), &self.t(&format!("{name}-desc")), Value::Switch(on));
        let language = self.world.options.iter().find(|o| o.key == "language");
        let mut all: Vec<Entry> = language.map(|o| self.option_entry(o, self.option_value(o))).into_iter().collect();
        if way == Way::Install {
            all.push(self.setup_folder_line(s));
            all.extend(s.in_menu.map(|on| switch("setup-in-menu", on)));
            all.extend(s.on_desktop.map(|on| switch("setup-on-desktop", on)));
        }
        if let Some((new, size)) = &s.newest {
            let help = self.tw("setup-newest-desc", &[("new", new), ("size", &self.megabytes(*size)), ("own", &self.world.version)]);
            all.push(Entry::new(self.id("setup-newest"), &self.t("setup-newest"), &help, Value::Switch(!s.keeps_own)));
        }
        all.extend(self.setup_keep(s));
        all
    }

    pub(crate) fn setup(&self) -> Page {
        let none = Installing::default();
        let s = self.world.installing.as_ref().unwrap_or(&none);
        match (s.part, s.done, &s.failed) {
            (Some(part), ..) => return self.setup_under_way(s, part),
            (_, Some(Settled::There), _) => return self.setup_done(s),
            (_, Some(Settled::Gone), _) => return self.setup_gone(s),
            (.., Some(why)) => return self.setup_failed(s, why),
            _ => {}
        }
        match self.setup_way(s) {
            Way::Install => self.setup_new(s),
            Way::Update => self.setup_there(s),
            Way::Remove => self.setup_goes(s),
        }
    }

    fn setup_new(&self, s: &Installing) -> Page {
        let newer = s.takes().map(|new| self.tw("setup-newer", &[("own", &self.world.version), ("new", new)]));
        let passing = s.passing.then(|| self.t("setup-passing"));
        let text = [Some(self.t("setup-text")), passing, Some(self.t("setup-all-set")), newer];
        self.setup_titled("setup")
            .with("set", Body::Options(self.setup_set(s, Way::Install).into()))
            .with("story", self.setup_story(text.into_iter().flatten().collect()))
            .with("act", Body::Items(Items::new("setup-act", vec![self.main("setup-ok", "setup-install-ok", Some(Sign::Down))])))
            .note(&self.step(1))
            .first("setup-ok")
    }

    /// It is there already: bring it up to date, or start it as it is.
    fn setup_there(&self, s: &Installing) -> Page {
        let (old, new) = (s.installed.as_deref().unwrap_or_default(), s.takes().unwrap_or(&self.world.version));
        // (the very same version once more: that puts right what is missing)
        let again = old == new;
        // (an old setup that somebody has kept, and no net)
        let back = !old.is_empty() && super::newest::after(old, new);
        let with = [("old", old), ("new", new)];
        let version = |key: &str, v: &str| self.state_line(&format!("setup-row:{key}"), &self.t(&format!("setup-row-{key}")), &self.tw("version", &[("version", v)]), None);
        let mut rows = vec![version("old", old)];
        rows.extend((!again).then(|| version(if back { "file" } else { "new" }, new)));
        if s.before.is_none() {
            rows.push(self.state_line("setup-row:settings", &self.t("setup-row-settings"), &self.t("setup-stay"), None));
        }
        let text = match () {
            _ if back => self.tw("setup-is-newer", &with),
            _ if again => self.t("setup-is-same"),
            _ => self.t("setup-there-text"),
        };
        let open = Item { help: self.t("setup-open-desc").into(), ..self.small("setup-open", "setup-open", None) };
        let install = Item {
            name: if back { self.tw("setup-older", &with) } else { self.t(if again { "setup-again" } else { "setup-update-ok" }) }.into(),
            help: if back { self.tw("setup-older-desc", &with).into() } else { "".into() },
            ..self.small("setup-ok", "setup-update-ok", None)
        };
        let remove = self.small("setup-remove", "setup-remove", None);
        // (what is best stands last, and is large)
        let (first, act) = match again || back {
            true => ("setup-open", vec![install, remove, Item { rank: Rank::Main, ..open }]),
            false => ("setup-ok", vec![open, remove, Item { rank: Rank::Main, ..install }]),
        };
        self.setup_titled("setup-there")
            .with("rows", Body::Items(Items::new("setup-rows", rows)))
            .with("set", Body::Options(self.setup_set(s, Way::Update).into()))
            .with("story", self.setup_story(vec![text]))
            .with("act", Body::Items(Items::new("setup-act", act)))
            .first(first)
    }

    /// Before it goes: what goes with it, and what stays.
    fn setup_goes(&self, s: &Installing) -> Page {
        let mut set = vec![Entry::new(self.id("setup-stay-settings"), &self.t("setup-keep"), &self.t("setup-stay-settings-desc"), Value::Switch(!s.drops_settings))];
        let goes = self.tw("setup-goes-too", &[("size", &self.megabytes(s.program))]);
        let mut rows = vec![Item { help: s.folder.as_str().into(), ..self.state_line("setup-row:program", &self.t("setup-row-program"), &goes, None) }];
        if s.copies > 0 {
            let only = s.only.join(", ");
            match only.is_empty() {
                // (they can be made again: nobody has to decide about them)
                true => rows.push(self.state_line("setup-row:copies", &self.t("setup-row-copies"), &self.tw("setup-goes-too", &[("size", &self.megabytes(s.copies))]), None)),
                false => {
                    let note = self.tw("setup-stay-only", &[("games", &only)]);
                    let help = format!("{note}\n{}", self.t("setup-stay-copies-desc"));
                    set.push(Entry::new(self.id("setup-stay-copies"), &self.t("setup-stay-copies"), &help, Value::Switch(!s.drops_copies)));
                }
            }
        }
        rows.push(self.state_line("setup-row:originals", &self.t("setup-row-originals"), &self.t("setup-stay-as"), None));
        let act = vec![self.small("setup-less", "setup-stays", None), self.main("setup-ok", "setup-remove-now", Some(Sign::Cross))];
        self.setup_titled("setup-remove-ask")
            .with("set", Body::Options(set.into()))
            .with("rows", Body::Items(Items::new("setup-rows", rows)))
            .with("story", self.setup_story(vec![self.t("setup-remove-text")]))
            .with("act", Body::Items(Items::new("setup-act", act)))
            .first("setup-less")
    }

    /// It goes. Of what cannot be had again one is asked once more.
    fn setup_remove(&mut self, ui: &mut Ui, s: &Installing) {
        // (a cache that can be made again goes with it, as the page says)
        let copies = s.copies > 0 && (s.drops_copies || s.only.is_empty());
        self.world.installing.iter_mut().for_each(|s| s.drops_copies = copies);
        let settings = s.drops_settings;
        let out = Out::Installing(SetupStep::Remove { settings, copies });
        let lost = [settings.then(|| self.t("setup-goes-settings")), (copies && !s.only.is_empty()).then(|| self.tw("setup-goes-copies", &[("size", &self.megabytes(s.copies))]))];
        let what = lost.into_iter().flatten().collect::<Vec<_>>();
        if what.is_empty() {
            return self.out(out);
        }
        let q = Question { text: what.join("\n"), ..self.question("setup-goes-ask", "", &["setup-goes-no", "setup-goes-yes"]) };
        self.over(ui, None, Place::Center, Over::Ask(q, Then::Do(vec![out])));
    }

    /// Back from the question whether it shall go, or from what did not work. False: this page is the first one.
    pub(crate) fn setup_back(&mut self) -> bool {
        let Some(s) = self.world.installing.as_mut().filter(|s| s.part.is_none() && s.done.is_none()) else { return false };
        let failed = s.failed.take().is_some();
        s.full = None;
        self.at.setup.opened = false;
        failed || !s.removing && std::mem::take(&mut self.at.setup.removes)
    }

    pub(crate) fn on_setup(&mut self, ui: &mut Ui, e: &Event, name: &str) {
        let press = e.what == What::Press;
        let Some(s) = self.world.installing.clone().filter(|s| s.part.is_none()) else { return };
        if let Some(done) = s.done {
            return match name {
                "setup-play" if press && done == Settled::There => self.out(Out::Installing(SetupStep::Play)),
                "setup-close" if press => self.out(Out::Installing(SetupStep::Close)),
                "setup-aside" if press => s.aside.into_iter().for_each(|f| self.out(Out::ShowFolder(f))),
                _ => {}
            };
        }
        let step = match (&e.what, name) {
            (What::Press, "setup-remove") => {
                self.at.setup.removes = true;
                return;
            }
            (What::Press, "setup-less") => {
                if !self.setup_back() {
                    self.out(Out::Installing(SetupStep::Close));
                }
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
            (What::Press, "setup-open") => {
                self.at.setup.opened = true;
                SetupStep::Open
            }
            (What::Switch(on), "setup-newest") => {
                return self.world.installing.iter_mut().for_each(|s| s.keeps_own = !on);
            }
            (What::Switch(on), "setup-in-menu" | "setup-on-desktop") => {
                let of = self.world.installing.as_mut().map(|s| if name == "setup-in-menu" { &mut s.in_menu } else { &mut s.on_desktop });
                return of.into_iter().for_each(|v| *v = Some(*on));
            }
            (What::Press, "setup-ok") => match self.setup_way(&s) {
                // (what did not work is tried once more)
                _ if s.failed.is_some() && self.at.setup.opened => SetupStep::Open,
                Way::Remove => return self.setup_remove(ui, &s),
                Way::Install if s.shorter.is_some() => {
                    let near = s.shorter.unwrap_or_default();
                    let text = format!("{}\n\n{}", self.t("setup-deep-text"), self.tw("setup-deep-near", &[("near", &near)]));
                    let q = Question { text, ..self.question("setup-deep", "", &["setup-deep-other", "setup-deep-take"]) };
                    return self.over(ui, None, Place::Center, Over::Ask(q, Then::Shorter(near)));
                }
                _ => {
                    self.at.setup.opened = false;
                    SetupStep::Install
                }
            },
            _ => return self.on_options(ui, e, name),
        };
        self.out(Out::Installing(step));
    }
}

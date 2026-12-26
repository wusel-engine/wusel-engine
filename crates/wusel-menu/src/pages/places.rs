// SPDX-License-Identifier: GPL-3.0-or-later

//! Where everything of ours lies on this computer (`places`), with the ways to have it all in one
//! folder, and what of it can go (`cleanup`). There only what somebody has ticked goes, after a
//! question; nothing is ticked beforehand.

use crate::{
    menu::{Menu, Over, Question, Then},
    out::{Out, PlacesStep},
    world::*,
};
use wusel_ui::{
    node::Sign,
    page::*,
    ui::{Event, Place, Ui, What},
};

/// What can go, by the beginning of its id, in the order of the page: the heading, and what is
/// under it.
const GROUPS: [(&str, &[&str]); 4] =
    [("cleanup-games", &["copy", "begun"]), ("cleanup-programs", &["old", "installed", "file", "release"]), ("cleanup-kept", &["aside", "data"]), ("cleanup-again", &["caches"])];

fn kind(l: &Lies) -> &str {
    l.id.split(':').next().unwrap_or_default()
}

/// A copy of a game whose own folder is not there any more.
fn only_one(l: &Lies) -> bool {
    l.dear && kind(l) == "copy"
}

impl Menu {
    /// The way to it, among the general options.
    pub(crate) fn places_entry(&self) -> Option<Entry> {
        self.world.places.as_ref().map(|_| self.opener("places", &self.t("places"), &self.t("places-help")))
    }

    pub(crate) fn places(&self) -> Page {
        let none = Places::default();
        let p = self.world.places.as_ref().unwrap_or(&none);
        let folder = |l: &Lies| {
            let name = self.t(&format!("lies-{}", kind(l)));
            let name = if l.bytes > 0 { self.tw("own-game", &[("name", &name), ("size", &self.megabytes(l.bytes))]) } else { name };
            let folder = l.folder.display().to_string();
            let help = if ["settings", "launcher"].contains(&kind(l)) { format!("{} {folder}", self.t(&format!("lies-{}-desc", kind(l)))) } else { folder };
            Entry::new(self.id(&format!("place:{}", l.id)), &name, &help, Value::Press(self.t("show-folder").into()))
        };
        let mut all = vec![self.head("now", &self.t(if p.looking { "own-looking" } else { "places-now" }))];
        all.extend(p.ours.iter().map(folder));
        let copies = self.can_copy().then(|| self.opener("own-copies", &self.t("own-copies"), &self.t("own-copies-do-help")));
        let together: Vec<Entry> = copies.into_iter().chain(self.where_it_lives()).collect();
        if !together.is_empty() {
            all.push(self.head("together", &self.t("places-together")));
            all.extend(together);
        }
        all.push(self.head("clean", &self.t("cleanup")));
        all.push(self.opener("cleanup", &self.t("cleanup-way"), &self.t("cleanup-help")));
        let first = all.iter().find(|e| !matches!(e.value, Value::Head)).map(|e| e.id).unwrap_or_default();
        Page { told: Some(self.told("places-help", [].into())), ..Page::new("places", "places", &self.t("places")) }.with("main", Body::Options(all.into())).first(first)
    }

    pub(crate) fn on_places(&mut self, ui: &mut Ui, e: &Event, name: &str) {
        match (&e.what, name.strip_prefix("place:")) {
            (What::Press, Some(id)) => {
                let folder = self.world.places.iter().flat_map(|p| &p.ours).find(|l| l.id == id).map(|l| l.folder.clone());
                folder.into_iter().for_each(|f| self.out(Out::ShowFolder(f)));
            }
            (What::Press, None) if ["cleanup", "own-copies"].contains(&name) => self.open(ui, name),
            _ => self.on_options(ui, e, name),
        }
    }

    /// Everything is beside the program since the last start: may the old place go? Asked once.
    pub fn tell_moved(&mut self, ui: &mut Ui) {
        if self.page() != "start" || !self.sheets.is_empty() || self.world.first {
            return;
        }
        let Some((folder, bytes)) = self.world.keeping.old.take() else { return };
        let text = self.tw("moved-text", &[("folder", &folder), ("size", &self.megabytes(bytes))]);
        let q = Question { text, ..self.question("moved", "", &["moved-stays", "moved-goes"]) };
        self.out(Out::OldPlace(false));
        self.over(ui, None, Place::Center, Over::Ask(q, Then::Do(vec![Out::OldPlace(true)])));
    }

    /// The name of something that can go, with its size.
    fn spare_name(&self, l: &Lies) -> String {
        let name = self.tw(&format!("spare-{}", kind(l)), &[("name", &l.name)]);
        self.tw("own-game", &[("name", &name), ("size", &self.megabytes(l.bytes))])
    }

    pub(crate) fn cleanup(&self) -> Page {
        let none = Places::default();
        let p = self.world.places.as_ref().unwrap_or(&none);
        let row = |l: &Lies| {
            let of = if only_one(l) { "spare-copy-last".into() } else { format!("spare-{}-desc", kind(l)) };
            let help = format!("{} {}", self.t(&of), l.folder.display());
            Entry { off: p.busy, ..Entry::new(self.id(&format!("spare:{}", l.id)), &self.spare_name(l), &help, Value::Switch(l.on)) }
        };
        let mut all = Vec::new();
        for (title, kinds) in GROUPS {
            let of: Vec<Entry> = kinds.iter().flat_map(|k| p.spare.iter().filter(move |l| kind(l) == *k)).map(row).collect();
            if !of.is_empty() {
                all.push(self.head(title, &self.t(title)));
                all.extend(of);
            }
        }
        if all.is_empty() {
            all.push(self.head("none", &self.t(if p.looking { "own-looking" } else { "cleanup-none" })));
        }
        // (nobody looks through somebody's downloads without being asked to)
        if p.downloads == Some(false) {
            all.push(Entry { off: p.looking, ..Entry::new(self.id("spare-downloads"), &self.t("spare-downloads"), &self.t("spare-downloads-desc"), Value::Press(self.t("downloads").into())) });
        }
        let ticked = p.ticked();
        let bytes = self.megabytes(ticked.iter().map(|l| l.bytes).sum());
        let mut act = self.small("cleanup-ok", "cleanup-ok", Some(Sign::Cross));
        act.name = if ticked.is_empty() { act.name } else { self.tw("own-game", &[("name", &act.name), ("size", &bytes)]).into() };
        act.locked = ticked.is_empty() || p.busy || p.looking;
        act.help = self.t(if ticked.is_empty() { "presets-mark-some" } else { "cleanup-help" }).into();
        let first = all.iter().find(|e| !matches!(e.value, Value::Head)).map(|e| e.id).unwrap_or_default();
        Page { told: Some(self.told(if p.busy { "cleanup-now" } else { "cleanup-help" }, [].into())), ..Page::new("cleanup", "cleanup", &self.t("cleanup")) }
            .with("main", Body::Options(all.into()))
            .with("act", self.small_items("cleanup-act", vec![act]))
            .first(first)
    }

    pub(crate) fn on_cleanup(&mut self, ui: &mut Ui, e: &Event, name: &str) {
        let Some(p) = self.world.places.as_mut().filter(|p| !p.busy) else { return };
        match (&e.what, name.strip_prefix("spare:")) {
            (What::Switch(on), Some(id)) => p.spare.iter_mut().filter(|l| l.id == id).for_each(|l| l.on = *on),
            (What::Press, None) if name == "spare-downloads" => {
                p.downloads = Some(true);
                self.out(Out::Places(PlacesStep::Look));
            }
            (What::Press, None) if name == "cleanup-ok" => {
                let Some(p) = self.world.places.as_ref().filter(|p| !p.looking && !p.ticked().is_empty()) else { return };
                let ticked = p.ticked();
                let mut text = vec![ticked.iter().map(|l| self.spare_name(l)).collect::<Vec<_>>().join("\n")];
                for (word, dear) in [("cleanup-dear", false), ("cleanup-last", true)] {
                    if ticked.iter().any(|l| l.dear && only_one(l) == dear) {
                        text.push(format!("*{}*", self.t(word)));
                    }
                }
                text.push(self.t("cleanup-text"));
                let q = Question { text: text.join("\n\n"), ..self.question("cleanup-ask", "", &["no", "cleanup-ok"]) };
                self.over(ui, None, Place::Center, Over::Ask(q, Then::Do(vec![Out::Places(PlacesStep::Take)])));
            }
            _ => {}
        }
    }
}

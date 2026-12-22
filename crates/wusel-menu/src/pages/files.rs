// SPDX-License-Identifier: GPL-3.0-or-later

//! Which games were found where, and how to add one.

use super::{List, TAGS, library::Library};
use crate::{
    menu::{Menu, Over, Question, Then},
    out::Out,
    thanks::SHOPS,
    words::plain,
    world::*,
};
use wusel_ui::{
    node::Sign,
    page::*,
    ui::{Event, Place, Ui, What},
};

impl Menu {
    /// The files of a free game among the things to load.
    fn free_data(&self, t: &str) -> Option<&Offer> {
        self.world.library.iter().find(|o| o.kind == OfferKind::Data && o.tag == t).filter(|_| self.world.can.library)
    }

    fn game_files(&self, t: &str) -> GameFiles {
        let found = self.world.games.iter().find(|g| g.tag == t).cloned();
        found.unwrap_or_else(|| GameFiles { tag: t.into(), ..GameFiles::default() })
    }

    fn file_items(&self) -> Items {
        self.kept("file-list", &self.at.files, || {
            let make = |t: &str| {
                let g = self.game_files(t);
                let note = match (&g.problem, &g.folder) {
                    (Some(_), _) => self.t("files-problem"),
                    (None, Some(_)) if g.edition.is_empty() => self.t("files-found"),
                    (None, Some(_)) => g.edition.clone(),
                    (None, None) => self.t("files-missing"),
                };
                Item {
                    badge: badge(t).into(),
                    note: note.into(),
                    pic: self.pic(Picture::Game(t.into())),
                    help: self.t(if self.world.can.folders { "files-help" } else { "files-type-help" }).into(),
                    sign: Some(if g.folder.is_some() && g.problem.is_none() { Sign::Check } else { Sign::Lock }),
                    ..Item::new(self.id(&format!("folder:{t}")), &self.t(&format!("game-{t}")))
                }
            };
            TAGS.iter().map(|t| make(t)).collect()
        })
    }

    pub(crate) fn files(&self) -> Page {
        let items = self.file_items();
        let l = &self.at.files;
        let row = self.seen_row(&items, l).unwrap_or_default();
        let g = self.game_files(row.trim_start_matches("folder:"));
        let mut lines = Vec::new();
        if let Some(why) = &g.problem {
            lines.push(format!("*{}*", plain(why)));
        }
        match &g.folder {
            Some(f) => lines.push(plain(&f.display().to_string())),
            None => lines.push(plain(&self.t("files-missing"))),
        }
        lines.push(String::new());
        lines.push(plain(&self.t(&format!("files-text-{}", g.tag))));
        let first = items.chosen.map(|n| items.items[n].id).unwrap_or_default();
        let row = self.chosen_row(&items, l).unwrap_or_default();
        let chosen = self.game_files(row.trim_start_matches("folder:"));
        let mut act = vec![self.main("rescan", "rescan", Some(Sign::Search))];
        if self.world.can.folders {
            act.push(self.small("type", "folder-type", Some(Sign::Keyboard)));
        }
        if chosen.folder.is_none() {
            // where to get what is missing
            if self.free_data(&chosen.tag).is_some() {
                act.push(self.small("get", "files-get", Some(Sign::Down)));
            }
            for (n, (_, shop, _)) in SHOPS.iter().enumerate().filter(|(_, s)| s.0 == chosen.tag) {
                act.push(super::named(self.small(&format!("shop:{n}"), "files-shop", Some(Sign::Globe)), shop));
            }
        }
        let title = self.t(&format!("game-{}", g.tag));
        Page::new("files", "files", &self.t("files"))
            .with("main", Body::Items(items))
            .with("story", Body::Story { title: title.into(), text: lines.join("\n").into(), pic: self.pic(Picture::Game(g.tag.clone())) })
            .with("act", Body::Items(Items::new("files-act", act)))
            .with("help", Body::Explain(2))
            .first(first)
    }

    pub(crate) fn on_files(&mut self, ui: &mut Ui, e: &Event, name: &str) {
        if e.what != What::Press {
            return;
        }
        if let Some(t) = name.strip_prefix("folder:") {
            self.at.files.chosen = name.into();
            return if self.world.can.folders { self.out(Out::ChooseFolder(t.into())) } else { self.type_folder(ui) };
        }
        match name {
            "rescan" => self.out(Out::Rescan),
            "type" => self.type_folder(ui),
            "get" => {
                let items = self.file_items();
                let row = self.chosen_row(&items, &self.at.files).unwrap_or_default();
                let found = self.free_data(row.trim_start_matches("folder:")).map(|o| (o.tag.clone(), format!("item:{}", o.id)));
                if let Some((game, chosen)) = found {
                    self.at.library = Library { list: List { game, chosen, ..List::default() }, ..Library::default() };
                    self.open(ui, "library");
                }
            }
            _ => {
                if let Some(s) = name.strip_prefix("shop:").and_then(|n| SHOPS.get(n.parse::<usize>().ok()?)) {
                    self.out(Out::Web(s.2.into()));
                }
            }
        }
    }

    fn type_folder(&mut self, ui: &mut Ui) {
        let items = self.file_items();
        let Some(row) = self.chosen_row(&items, &self.at.files) else { return };
        let g = self.game_files(row.trim_start_matches("folder:"));
        let now = g.folder.as_ref().map_or(String::new(), |f| f.display().to_string());
        let q = Question {
            title: self.t(&format!("game-{}", g.tag)),
            input: Some((now, self.t("folder-hint"), 1000)),
            ..self.question("", "folder-text", &["cancel", "ok"])
        };
        self.over(ui, None, Place::Center, Over::Ask(q, Then::Folder(g.tag)));
    }
}

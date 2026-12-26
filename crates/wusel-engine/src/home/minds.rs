// SPDX-License-Identifier: GPL-3.0-or-later

//! Computer players that people make here (`wusel-mind`): their files, their
//! list, and the editor among the pages.

use super::Home;
use crate::{online, outside, paths};
use std::cell::RefCell;
use std::rc::Rc;
use wusel_match::ai::{self, Ai};
use wusel_menu::{
    Insert,
    words::Say,
    world::{Mind, World},
};
use wusel_mind::play::{self, Made};
use wusel_mind::recipe::Recipe;
use wusel_mind::store::{Kept, Store};
use wusel_mind_ui::{Editor, Out, With};
use wusel_ui::{
    page::Page,
    ui::{Event, Ui},
};

/// Once, when the program starts: computer players that came with a match
/// work, and the player's own ones can be chosen.
pub fn install() {
    play::install();
    wusel_ai_s3::register();
    wusel_ai_wl::register();
    all();
}

fn store() -> Store {
    Store::new(paths::user_dir().join("minds"))
}

fn register(recipe: Recipe) {
    if let Some(m) = Made::new(recipe) {
        ai::register(m);
    }
}

/// For the list. A program (`.lua`) may have changed since somebody looked last: all of them can be
/// chosen as they are now.
pub(super) fn all() -> Vec<Mind> {
    let (good, damaged) = store().all();
    for d in damaged {
        log::warn!("computer player {}: {}", d.path.display(), d.why);
    }
    let one = |k: Kept| {
        register(k.recipe.clone());
        shown(k.recipe, k.own)
    };
    good.into_iter().map(one).collect()
}

fn shown(recipe: Recipe, own: bool) -> Mind {
    let json = serde_json::to_value(&recipe).unwrap_or_default();
    let mut m = Mind { id: recipe.id.clone(), name: recipe.name.clone(), author: recipe.author.clone(), text: recipe.about.clone(), own, recipe: json, ..Mind::default() };
    if let Some(made) = Made::new(recipe) {
        (m.tribes, m.cheats) = (made.about().tribes.clone(), made.about().cheats.clone());
    }
    m
}

/// The editor as a page. It keeps what was changed when the page goes.
struct Desk(Rc<RefCell<Editor>>);

impl Insert for Desk {
    fn page(&self, _: &World, _: &Say) -> Page {
        self.0.borrow().page()
    }

    fn event(&mut self, ui: &mut Ui, _: &mut World, e: &Event) -> bool {
        self.0.borrow_mut().event(ui, e)
    }
}

impl Drop for Desk {
    fn drop(&mut self) {
        self.0.borrow_mut().pause();
    }
}

/// The editor that is open.
pub(super) type Open = Option<Rc<RefCell<Editor>>>;

impl Home {
    fn edit(&mut self, recipe: Recipe) {
        let with = With {
            language: crate::tr::language(),
            author: crate::platform::get().player_name(),
            engine: online::VERSION.into(),
            book: online::rulebook(true).map_err(|e| log::warn!("no rules to try a computer player: {e:#}")).ok(),
        };
        let editor = Rc::new(RefCell::new(Editor::new(recipe, with)));
        self.minds = Some(editor.clone());
        self.menu.insert(&mut self.ui, Box::new(Desk(editor)));
    }

    pub(super) fn new_mind(&mut self) {
        self.edit(Recipe::default());
    }

    pub(super) fn edit_mind(&mut self, id: &str) {
        if let Some(k) = store().all().0.into_iter().find(|k| k.recipe.id == id && k.own) {
            self.edit(k.recipe);
        }
    }

    pub(super) fn copy_mind(&mut self, id: &str) {
        let Some(k) = store().all().0.into_iter().find(|k| k.recipe.id == id) else { return };
        let copy = k.recipe.copy(&k.recipe.name, &crate::platform::get().player_name());
        self.keep_mind(&copy);
        self.edit(copy);
    }

    fn keep_mind(&mut self, recipe: &Recipe) {
        match store().keep(recipe, true) {
            Ok(_) => register(recipe.clone()),
            Err(e) => self.error(&e.to_string()),
        }
        self.list_minds();
    }

    pub(super) fn delete_mind(&mut self, id: &str) {
        if let Some(k) = store().all().0.into_iter().find(|k| k.recipe.id == id) {
            match store().delete(&k.recipe) {
                Ok(()) => ai::forget(id),
                Err(e) => self.error(&e.to_string()),
            }
        }
        self.list_minds();
    }

    /// Somebody pasted one.
    pub(super) fn read_mind(&mut self, json: serde_json::Value) {
        let read = Recipe::from_value(json).map(|(r, _)| shown(r, false)).map_err(|e| e.text(&crate::tr::language()));
        self.menu.mind_read(&mut self.ui, read);
    }

    pub(super) fn take_mind(&mut self, mind: Mind) {
        match Recipe::from_value(mind.recipe).map_err(|e| e.text(&crate::tr::language())).and_then(|(r, _)| store().take(r).map_err(|e| e.to_string())) {
            Ok(recipe) => register(recipe),
            Err(e) => self.error(&e),
        }
        self.list_minds();
    }

    fn list_minds(&mut self) {
        self.menu.world.minds = all();
        self.menu.refresh(&mut self.ui);
    }

    /// Every frame: what the editor asks for, and news of a match it tries.
    pub(super) fn look_editor(&mut self) {
        let Some(open) = self.minds.clone() else { return };
        let (all, pictures, changed) = {
            let mut e = open.borrow_mut();
            e.tick();
            (e.take(), e.take_pictures(), e.take_changed())
        };
        for (pic, i) in pictures {
            self.ui.picture(pic, i.w as f32, i.h as f32);
            self.fresh.push_back((pic, i));
        }
        for out in all {
            match out {
                Out::Keep(recipe) => self.keep_mind(&recipe),
                Out::Copy(text) => outside::copy(&text),
                Out::Paste => open.borrow_mut().paste(&mut self.ui, &outside::paste()),
            }
        }
        if Rc::strong_count(&open) == 2 {
            // the page is gone: only this and the one in `self` are left
            self.minds = None;
        } else if changed {
            self.menu.refresh(&mut self.ui);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shared_one_is_shown_as_it_is() {
        let recipe = Recipe { id: "mind-otter".into(), name: "Otter".into(), author: "Anna".into(), games: vec!["s4".into(), "s2".into()], ..Recipe::default() };
        let m = shown(recipe.clone(), false);
        assert_eq!((m.id.as_str(), m.name.as_str(), m.author.as_str(), m.own), ("mind-otter", "Otter", "Anna", false));
        assert!(!m.tribes.is_empty() && m.cheats.is_empty());
        let (again, problems) = Recipe::from_value(m.recipe).unwrap();
        assert_eq!((again.name, problems.len()), (recipe.name, 0));
    }
}

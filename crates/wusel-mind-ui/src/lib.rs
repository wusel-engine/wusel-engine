// SPDX-License-Identifier: GPL-3.0-or-later

//! The page on which players make their own computer players, without a word about how it looks:
//! it says what is there ([`wusel_ui::page`]), a skin draws it. Everything is picked or slid;
//! only the names are typed.
//!
//! [`Editor`] has the shape of a page from outside in a menu: [`Editor::page`] is what is there
//! now, [`Editor::event`] what somebody did. The program around it carries out
//! [`Editor::take`], and calls [`Editor::tick`] every frame while a try is under way:
//!
//! ```no_run
//! use wusel_mind::{recipe::Recipe, store::Store};
//! use wusel_mind_ui::{Editor, Out, With};
//! # let (mut ui, book): (wusel_ui::ui::Ui, wusel_match::Rulebook) = todo!();
//! # let events: Vec<wusel_ui::ui::Event> = Vec::new();
//! let store = Store::new("minds");
//! let with = With { language: "de".into(), author: "Anna".into(), engine: "0.9".into(), book: Some(book) };
//! let mut editor = Editor::new(Recipe::default(), with);
//! ui.open(editor.page());
//! // every frame:
//! for e in &events {
//!     if editor.event(&mut ui, e) {
//!         ui.back(); // done
//!     }
//! }
//! editor.tick();
//! for (pic, image) in editor.take_pictures() {
//!     ui.picture(pic, image.w as f32, image.h as f32); // and give it to the renderer
//! }
//! for o in editor.take() {
//!     match o {
//!         Out::Keep(recipe) => drop(store.keep(&recipe, true)), // and register it again
//!         Out::Copy(_text) => {}   // to the clipboard
//!         Out::Paste => {}         // answer with Editor::paste
//!     }
//! }
//! if editor.take_changed() {
//!     ui.set("mind", editor.page());
//! }
//! ```

mod editor;
mod pages;
pub mod trial;
pub mod words;

pub use editor::{Editor, Out, With};

/// Every kind of page there is, for tests and pictures of skins: a name, the tab, and the way
/// from there ([`Editor::walk`]).
#[doc(hidden)]
pub const PAGES: [(&str, usize, &[(&str, usize)]); 19] = [
    ("start", 0, &[]),
    ("character", 1, &[]),
    ("plan", 2, &[]),
    ("rules", 3, &[]),
    ("cheats", 4, &[]),
    ("try", 5, &[]),
    ("style", 0, &[("style", 0)]),
    ("stage", 2, &[("stage", 0)]),
    ("last-stage", 2, &[("stage", 1)]),
    ("want", 2, &[("stage", 0), ("want", 0)]),
    ("rule", 3, &[("rule", 0)]),
    ("when", 3, &[("rule", 0), ("when", 0)]),
    ("then", 3, &[("rule", 0), ("then", 0)]),
    ("ask", 3, &[("rule", 0), ("ask", 0)]),
    ("ask-of", 3, &[("rule", 0), ("ask-of", 0)]),
    ("deed", 3, &[("rule", 0), ("deed", 0)]),
    ("result", 5, &[("result", 0)]),
    ("script", 0, &[("script", 0)]),
    ("words", 0, &[("script", 0), ("words", 4)]),
];

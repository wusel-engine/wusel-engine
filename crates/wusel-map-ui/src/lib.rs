// SPDX-License-Identifier: GPL-3.0-or-later

//! The window of the map editor for all games.
//!
//! [`Desk`] is an open map with its tools: it takes what the devices report, changes the map
//! through [`wusel_map::edit::Editor`], and draws the land and the interface. What only the
//! program around it can do comes back as [`Out`].
//!
//! * The land is drawn by a [`Canvas`]: [`canvas::plain::Plain`] needs no files of any game,
//!   [`canvas::s2`] and [`canvas::s3`] draw with the pictures of Settlers II and III, and the
//!   program can bring others. [`canvas::open`] takes the one that fits.
//! * The interface are pages of `wusel-ui` in the look of the menu. The bars over the land are
//!   the kind `land` of `wusel_menu::land`, everything else are ordinary pages and sheets.
//! * Texts are in `i18n` ([`TEXTS`]), names of buildings and the like come from the program.
//! * Somebody can draw a rough sketch, from which the generator makes the map ([`Desk::begin_sketch`]).
//! * Saving, checking the whole map and random maps happen in a thread ([`keep`]).
//!
//! ```no_run
//! # type Skin = std::rc::Rc<dyn wusel_ui::skin::Skin>;
//! # fn example(skin: Skin, gpu: wusel_gpu::Gpu, view: wgpu::TextureView, format: wgpu::TextureFormat) -> anyhow::Result<()> {
//! use wusel_map::doc::{Document, Game};
//! use wusel_map_ui::{Desk, Out, With, canvas::plain::Plain};
//!
//! let map = Document::new(Game::S4, 0, 256, 256)?;
//! let mut desk = Desk::new(map, None, With::new(skin, format, move |_| Box::new(Plain::new(format))));
//! // for every picture, after `desk.window_event(..)` for the events of the window:
//! for out in desk.frame(1.0 / 60.0, (1280, 720)) {
//!     match out {
//!         Out::Leave => {}      // back to the menu; everything is saved or given up
//!         Out::Try(trial) => {} // play `trial.file`, then come back to this desk
//!         _ => {}
//!     }
//! }
//! desk.render(&gpu, &view, (1280, 720));
//! # Ok(())
//! # }
//! ```

mod acts;
pub mod canvas;
mod desk;
pub mod eye;
pub mod hand;
pub mod keep;
pub mod look;
pub mod marks;
mod named;
mod pages;
mod paper;
mod picked;
mod script;
mod words;

pub use canvas::{Canvas, Moment};
pub use desk::{Desk, Drag, Out, Trial, With};
pub use words::{Names, TEXTS, Words};

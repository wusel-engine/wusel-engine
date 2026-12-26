//! The in-game interface of The Settlers III: the panel at the left with the
//! small map and all its pages, input by mouse, touch, keyboard or controller,
//! for one player or for up to twelve on one screen.
//!
//! The crate knows no simulation. The engine implements [`game::Game`], which
//! answers what the open page wants to show, gives each player's input as
//! [`input::Event`]s to that player's [`Ui`], and gets [`game::Action`]s back.
//! Painting is a list of [`paint::Draw`] commands without a graphics card
//! ([`Ui::paint`]); [`gpu::Renderer`] puts them on the screen.
//!
//! ```no_run
//! # use wusel_ui_s3::{*, game::*, input::*, look::Fonts, words::Language};
//! # fn demo(root: &std::path::Path, game: &dyn Game) -> anyhow::Result<()> {
//! let art = art::Art::open(root)?;
//! let look = std::sync::Arc::new(art.look(Language::German, Fonts::built_in())?);
//! let mut ui = Ui::new(look, Options::vanilla(), 1024, 768, Seat::Desk);
//! // For every picture: milliseconds that only rise.
//! let mut actions = ui.tick(game, 16);
//! ui.event(game, Event::Moved { x: 40.0, y: 370.0 });
//! let reply = ui.event(game, Event::Pressed(Button::Left));
//! actions.extend(reply.actions);
//! for action in actions {
//!     if action.is_command() { /* to all players' simulations */ } else { /* to the client */ }
//! }
//! let commands = ui.paint(game);
//! # Ok(()) }
//! ```
//!
//! What is in the world (selection frames, work areas, where a building fits,
//! smoke of messages) is drawn by the engine, which reads [`Ui::mode`] and
//! [`Ui::panel_width`] for it. Places on the map are [`game::Spot`]s: pixels of
//! the view, or points if the player clicked on the small map.
//!
//! # Large and small views
//!
//! A large view (from 640 x 480) looks like the original: the panel in one of
//! its three sizes, from 1280 x 960 on enlarged by whole numbers. In a small
//! one (down to 480 x 270), and in every view with [`Seat::Couch`], the map has
//! the whole view; a strip at the bottom opens one page at a time in a window
//! in the middle. The groups of controls of a page are set anew into the space
//! there is, on several pages if need be. See [`layout`].
//!
//! # Controller
//!
//! [`input::Key::Bar`] leads to the panel or the strip and back,
//! [`input::Event::Focus`] moves the choice, [`input::Key::Confirm`] presses
//! the chosen control or takes hold of a bar, which left and right then
//! change, [`input::Key::Back`] lets go or closes, [`input::Key::Next`] and
//! [`input::Key::Previous`] turn pages and tabs. While [`Ui::wants_keys`] is
//! false the stick moves the engine's cursor on the map; pressing there is a
//! pointer event at that place.
//!
//! # Where the pages come from
//!
//! M: the manual that comes with the game shows it, compared side by side; an
//! arrangement marked so is certain. J: places and pictures from JSettlers,
//! whose authors took them from the original. T: only the game's texts and
//! pictures for it are known, the arrangement is made up from them.
//!
//! | Page | From | Uncertain |
//! |---|---|---|
//! | Panel, small map with its four buttons, tabs | M, J | - |
//! | Buildings: resources | M, J | - |
//! | Buildings: food, military, others | J | the order, above all the machine hall's place |
//! | Goods in stock | J | - |
//! | Tools and weapons | J, one row in M | - |
//! | Distribution | M, J, compared with the running game | - |
//! | Transport | J | - |
//! | Settlers | J | which kinds are counted where |
//! | Professions | M, J | steps of five percent |
//! | Soldiers, promotion, recruitment | M, J | - |
//! | Production | M | the scale above 1 |
//! | Workshop, mine, farm, smith, site | M, J | - |
//! | Towers and castle | M, J | soldiers' places other than the castle's |
//! | Store | J, T | the button for all stores |
//! | Marketplace | M, J | - |
//! | Landing dock | J, its buttons in M | the button for the dock |
//! | Shipyard | J, T | places of its buttons |
//! | Machine hall | T | places of its buttons |
//! | "Do you really want to crush this building?" | T | places |
//! | Priest | M, J | - |
//! | Soldiers, specialists, machines selected | T | the arrangement; JSettlers has its own |
//! | Ship | T | everything |
//! | Message | M | long texts |
//! | Players and chat | T | the arrangement |
//! | System: save, quit | T | the arrangement |
//! | Load, settings | new | the original has them outside of a game |
//! | End of the match | its picture, T | columns' edges, buttons, headline |
//! | Diplomacy | new | as far as known, sides are chosen before the match |
//! | Statistics | new | the original has numbers only after a match |
//! | Letters, small map as a window, strip | new | for controllers and small views |
//!
//! # Differences from JSettlers
//!
//! - Its page for production is empty, and it has none for messages, machine
//!   halls, the players and the end of the match. These follow the manual, or
//!   where that shows nothing, the other pages.
//! - The Egyptian healer and shipyard, and the two strips for routes by land
//!   and by sea, are mixed up in its tables. Here they are as in the files.
//! - Settlers and ships: its pages follow its own ideas and are not used.
//!
//! # Other things that differ or are not certain
//!
//! - The mouse is the manual's: the left button selects, with a rectangle or
//!   with Alt all of a kind, the right one sends, with Ctrl, Shift and Alt as
//!   [`game::Go`] says. Choosing a work area goes on until a right
//!   click. Dragging with the right button moves the map.
//! - In the original one building is placed at a time; Shift, or
//!   [`Options::keep_placing`], goes on. That Shift does this is an addition.
//! - The time is shown if the match has a limit, or among [`game::Game::numbers`].
//!   The manual's pictures show it, but not when.
//! - The place of the line for writing is a guess.
//! - Left out: dropping tools, of which only a text is known, and the anvil
//!   that shows how far a smith is.
//! - The original writes with the system's fonts; those here have letters of
//!   the same width. Korean and Japanese need a font from the system
//!   ([`look::Fonts::with`]). Texts too long for their place use a smaller
//!   font, then two lines.
//! - What a bar was set to is shown at once, for three seconds at most until
//!   the game has done it.
//! - A page from the tabs stays open while something is selected; what is
//!   selected later shows its own page.
//! - The table at the end fills the screen where its picture of 800 x 600 fits,
//!   otherwise it is a window.
//! - The statistics during a match are the only page with a window beside the panel, whose
//!   buttons choose what stands there.

pub mod art;
pub mod curves;
pub mod demo;
pub mod fingers;
pub mod game;
pub mod geom;
pub mod gpu;
pub mod guest;
pub mod input;
pub mod item;
pub mod kinds;
pub mod layout;
pub mod look;
pub mod options;
pub mod pages;
pub mod paint;
pub mod told;
pub mod ui;
pub mod words;

pub use options::Options;
pub use ui::{Reply, Seat, Shown, Ui};

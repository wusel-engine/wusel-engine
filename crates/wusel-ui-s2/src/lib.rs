//! The in-game interface of The Settlers II: the bar at the bottom, all
//! windows, input by mouse, touch, keyboard or controller, for one player or
//! for up to twelve on one screen.
//!
//! The crate knows no simulation. The engine implements [`game::Game`], which
//! answers what the open windows want to show, gives each player's input as
//! [`input::Event`]s to that player's [`Ui`], and gets [`game::Action`]s back.
//! Painting is a list of [`paint::Draw`] commands without a graphics card
//! ([`Ui::paint`]); [`gpu::Renderer`] puts them on the screen.
//!
//! ```no_run
//! # use wusel_ui_s2::{*, game::*, input::*, words::Language};
//! # fn demo(root: &std::path::Path, game: &dyn Game) -> Result<(), wusel_formats_s2::Error> {
//! let art = art::Art::open(root, wusel_formats_s2::terrain::Landscape::Greenland, &Nation::ALL)?;
//! let look = std::sync::Arc::new(art.look(root, Language::German));
//! let mut ui = Ui::new(look, Options::vanilla(), 1024, 768, Seat::Desk);
//! ui.event(game, Event::Moved { x: 500.0, y: 750.0 });
//! let reply = ui.event(game, Event::Pressed(Button::Left));
//! if !reply.taken { /* the click is for the map: ui.press_point(game, point) */ }
//! for action in reply.actions { /* to the simulation or the client */ }
//! let commands = ui.paint(game);
//! # Ok(()) }
//! ```
//!
//! # Large and small views
//!
//! A large view (from 640 x 480) looks like the original, enlarged by whole
//! numbers. In a small one (down to 480 x 270) only one window is seen at a
//! time, in the middle; opening another one from it puts it on top, closing
//! that one leads back. The groups of controls of a window are set anew into
//! the space there is, on several pages if need be, buttons and sliders are
//! larger and the smallest font is not used. See [`layout`].
//!
//! # Controller
//!
//! [`input::Event::Focus`] moves the choice, [`input::Key::Confirm`] presses
//! the chosen control or takes hold of a slider, which left and right then
//! change, [`input::Key::Back`] lets go or closes, [`input::Key::Next`] and
//! [`input::Key::Previous`] turn pages and tabs, [`input::Key::Bar`] leads to
//! the bar at the bottom. While [`Ui::wants_keys`] is false the stick moves the
//! cursor on the map; confirming there is [`Ui::press_point`].
//!
//! # Differences from the original
//!
//! "RttR" is Return to the Roots, from which most of the code comes. The
//! original's look was compared with the pictures in the manual (marked M);
//! where the manual has none, places and sizes are RttR's.
//!
//! | Window | In RttR | Here |
//! |---|---|---|
//! | Main selection (M) | changed: larger, diplomacy and more added | original; diplomacy with [`Options::diplomacy`] |
//! | Distribution (M) | changed: larger, coloured tabs, more goods | original |
//! | Transport | original | original; leather only in matches with leather |
//! | Tools | original, orders in numbers new | orders with [`Options::order_tools`] |
//! | Military (M) | original, bar for harbours new | seven bars; the eighth with [`Options::harbor_soldiers`]; without defenders where they are fixed |
//! | Stock (M: the store's) | original | original; wider with the goods of addons |
//! | Buildings, productivity | original, going to a building new | a click goes there with [`Options::find_buildings`] |
//! | General statistics (M) | changed: axis at the left, lowest value new | axis at the right; [`Options::statistics_from_lowest`] |
//! | Merchandise statistics | original | original, axis as above |
//! | Post office (M) | changed: treaties answered in it | original places; treaties only if the game sends such letters |
//! | Ship register (M) | changed: no button to the harbour of destination, "2/5" new | with that button; numbers with [`Options::ship_numbers`], ways to it with [`Options::find_ships`] |
//! | Map (M) | original | original |
//! | Observation window | original | original |
//! | Activity window with flags, roads, buildings, attack (M) | original; improving roads, telling allies new | original; donkey roads with [`Rules::donkey_roads`](game::Rules); telling allies left out |
//! | Road building | original | original |
//! | Production (M), military buildings, sites | original; "5/6", next building, soldiers' health new | [`Options::building_counts`], [`Options::next_building`], [`Options::soldier_health`] |
//! | Storehouse (M), headquarters, harbour | changed: collecting, exploration new | original; [`Options::collect_goods`], [`Options::exploration`] |
//! | Demolish, end of game, keyboard, "What is this?", mission | original | original |
//! | Game menu, save, load, music | changed | RttR's contents without its own settings; the save window fits 640 x 480 |
//! | Diplomacy | new | with [`Options::diplomacy`] |
//! | Building sequence, trade, economic progress | new | if the [`Rules`](game::Rules) of the match have them; larger pictures, fewer buttons |
//! | What computer players think | new, for developers | with [`Options::thoughts`], as pages of text |
//! | Letters on the screen | - | new, for controllers |
//! | Lesson | - | new, if the client has one ([`Game::lesson`](game::Game::lesson)) |
//!
//! Other things that differ or are not certain:
//!
//! - Pinning ([`Options::pin_windows`]) and joining windows
//!   ([`Options::snap_windows`]) are RttR's; the pin is only shown while the
//!   pointer is on the window. Sliders that follow the pointer and the wheel
//!   ([`Options::quick_sliders`]) are new.
//! - Numbers on sliders and four colours of bars ([`Options::percentages`])
//!   are RttR's. The original has green and orange; from which value on is
//!   read off the manual's pictures: 50 % is green, 30 % is orange.
//! - The manual shows a blue "i" in some windows; the files' "?" is used
//!   everywhere.
//! - A new window opens in the middle of the view, or beside the pointer if
//!   it belongs to a place on the map, and later where it was closed last.
//! - Titles too long for their window use the small font.
//! - What a slider was set to is shown at once, for three seconds at most until
//!   the game has done it. Switches show what the game says.
//! - Hints for what is chosen with keys are on the window's lower edge.
//! - Small views and everything about the choice by keys is new.

pub mod addons;
pub mod art;
pub mod demo;
pub mod fingers;
pub mod first;
pub mod frame;
pub mod game;
pub mod geom;
pub mod gpu;
pub mod input;
pub mod item;
pub mod kinds;
pub mod layout;
pub mod look;
pub mod options;
pub mod paint;
mod spare;
pub mod told;
pub mod ui;
pub mod window;
pub mod windows;
pub mod words;

pub use options::Options;
pub use ui::{Reply, Seat, Shown, Ui};

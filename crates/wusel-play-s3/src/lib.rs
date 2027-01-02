// SPDX-License-Identifier: GPL-3.0-or-later

//! The Settlers III to play: puts the rules (`wusel-s3`), the view
//! (`wusel-view-s3`), the interface (`wusel-ui-s3`) and the input
//! (`wusel-input`) together into something people sit down at, one to twelve
//! at one screen.
//!
//! The client owns the window, the match, the network and the sound. A
//! [`Table`] gets the state of the running match with every picture and
//! answers with what the people at it want: orders for the rules, and things
//! for the client ([`Out`]). It never changes the state, and the state may be
//! replaced by another one at any time. The crate for Settlers II has the same
//! shape.
//!
//! ```no_run
//! # use wusel_play_s3::*;
//! # fn play(gpu: &wusel_gpu::Gpu, format: wgpu::TextureFormat, target: &wgpu::TextureView,
//! #     state: &mut wusel_s3::state::State, size: (u32, u32)) -> anyhow::Result<()> {
//! let files = Files { s3: "The Settlers III".into(), s4: None };
//! // All players of the match, with the colours of the lobby.
//! let who = |name: &str, color, human| Who { name: name.into(), color, human, gone: false, guise: None };
//! let who = vec![who("Ann", [220, 30, 30], true), who("Computer", [30, 60, 230], false)];
//! // Those at this screen. `player: None` watches.
//! let seats = vec![Seat { player: Some(0), name: "Ann".into() }];
//! let mut table = Table::new(gpu, format, &files, state, who, seats, Options::recommended())?;
//! table.set_devices(wusel_input::devices::Devices::open(Default::default()));
//!
//! // With every event of the window: table.window_event(&event), and
//! // table.device_event(id, &event). With every picture:
//! table.mode(Mode { speed: 2.0, ..Mode::default() });
//! let news = state.take_notices();
//! // Seconds since the last picture, and how much of the running game frame
//! // (50 ms, two steps of the rules) is over.
//! let (dt, part) = (1.0 / 60.0, 0.5);
//! for out in table.frame(state, &news, dt, part, size) {
//!     match out {
//!         Out::Order { player, command } => {
//!             // At once here; in a network game after its way through the network.
//!             if let Err(why) = state.apply(player, &command) {
//!                 table.refused(player, &command, why);
//!             }
//!         }
//!         Out::Sound { seat, notice } => println!("speaker.notice: {seat} {notice:?}"),
//!         _ => {}
//!     }
//! }
//! table.render(gpu, target, size, state);
//! let listening = table.heard(0);
//! println!("speaker.update(&views, &heard): {} {}", listening.views.len(), listening.heard.len());
//! # Ok(())
//! # }
//! ```
//!
//! # What the client has to know
//!
//! - **Notices** are those of all steps since the last picture, in order and
//!   each once: anything that lends them, such as the news a match keeps. They
//!   become messages, sounds and marks on the map.
//! - **Messages** are not part of the state, nor is what was made in the last
//!   hour: save [`Table::memory`] beside it and give it back with
//!   [`Table::remember`].
//! - **Another state** (a savegame, a match that was put right again): call
//!   [`Table::reset`]. Pages stay open; messages that are newer than the state
//!   go. For another map or other players rather make a new table, with the
//!   names and colours of its players, and move the devices with
//!   [`Table::take_devices`].
//! - **Refused orders** are only explained if the client tells about them
//!   ([`Table::refused`]). Buildings that cannot stand somewhere are not
//!   ordered in the first place.
//! - **Sounds**: [`Table::heard`] after each [`Table::render`] has all that
//!   `Speaker::update` wants, [`Out::Sound`] is for `Speaker::notice`.
//! - **The pointer** is painted by the table, one for each person; hide the
//!   system's ([`Table::hides_pointer`]) and move it when told ([`Out::Pointer`]).
//! - **Seats**: with one seat all devices are that person's. With several,
//!   people sit down by pressing a button; [`Out::Seat`] tells who came and who
//!   is gone. [`Table::set_seats`] adds and removes seats during a match.
//! - **Saving, volumes, a limit of time**: fill in [`Table::client`].
//! - While [`Table::is_typing`], keys are text. [`Table::entry`] says which field the keyboard on the
//!   screen of a phone is for.
//!
//! # What belongs to whom
//!
//! | Module | For |
//! |---|---|
//! | [`table`] | everybody at the screen; the only one a client needs |
//! | [`seat`] | one person: a view, the interface, the pointer, what keys do |
//! | [`shared`] | what several people use: a player's messages and fog, pictures |
//! | [`terrain`], [`eyes`], `light`, [`marks`] | from the state to a scene |
//! | [`answers`], [`census`], [`letters`], [`names`] | from the state to the pages |
//! | [`orders`], [`selection`] | from the pages and the pointer to commands |
//! | [`sounds`], [`words`], [`keys`], [`options`], [`layout`], [`camera`] | as they say |
//! | [`solid`] | the land in 3D instead of the flat picture |
//! | [`trial`] | invented worlds, for tests and for trying things out |
//!
//! Views of the same player share a scene and the pictures on the graphics
//! card. Of the land only what is in a view is compared with the state a few
//! times a second, the rest little by little; what moves is only looked up near
//! a view.
//!
//! # Differences from the original
//!
//! | What | Original | Here |
//! |---|---|---|
//! | More than one view | not possible | up to twelve, as near to 16:9 as they get |
//! | Pages in small views | not possible | the panel's pages in a window, with a bar of buttons below |
//! | Kinds of planted trees | not known | one kind for each wood, from the place |
//! | Fish | not known | on some of the places where the rules have fish |
//! | Buildings behind the fog | as they were last seen | the same; after loading a savegame as they are now |
//! | Buildings that cannot stand somewhere | the order does nothing | the nearest place at most three points away, else a sound |
//! | Statistics after the match | curves | sums; tables and curves during it, if the client gives them ([`ClientInfo::standing`]) |
//!
//! With [`Options::vanilla`] everything that makes playing easier is off; what
//! is in the table stays.

pub mod answers;
pub mod camera;
pub mod census;
pub mod eyes;
pub mod keys;
pub use wusel_gpu::layout;
pub mod lent;
pub mod letters;
mod light;
pub mod marks;
pub mod names;
pub mod options;
pub mod orders;
pub mod out;
mod overlay;
mod rings;
pub mod seat;
pub mod selection;
pub mod shared;
mod signs;
pub mod solid;
pub mod sounds;
pub mod table;
pub mod terrain;
pub mod trial;
pub mod words;

pub use answers::ClientInfo;
pub use eyes::Stranger;
pub use options::Options;
pub use out::Out;
pub use seat::Seat;
pub use shared::{Mode, Who};
pub use solid::{Detail, Find, Solid};
pub use sounds::Listening;
pub use table::{Files, Table};
pub use terrain::Among;
/// A tribe of Settlers IV whose pictures a player can have ([`Who::guise`]).
pub use wusel_looks::equals::Tribe as Guise;

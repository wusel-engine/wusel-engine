// SPDX-License-Identifier: GPL-3.0-or-later

//! The Settlers II to play: puts the rules (`wusel-s2`), the view
//! (`wusel-view-s2`, `wusel-looks`), the interface (`wusel-ui-s2`) and the
//! input (`wusel-input`) together into something people sit down at, one to
//! twelve at one screen.
//!
//! The client owns the window, the match, the network and the sound. A
//! [`Table`] gets the state of the running match with every picture and
//! answers with what the people at it want: orders for the rules, and things
//! for the client ([`Out`]). It never changes the state, and the state may be
//! replaced by another one at any time.
//!
//! ```no_run
//! # use wusel_play_s2::*;
//! # fn play(gpu: &wusel_gpu::Gpu, format: wgpu::TextureFormat, target: &wgpu::TextureView,
//! #     map: &wusel_formats_s2::Map, state: &mut wusel_s2::State, size: (u32, u32)) -> anyhow::Result<()> {
//! let files = Files { s2: "The Settlers II".into(), more: Vec::new(), s3: None, s4: None, s1: None };
//! let who = |name: &str, color| Who { name: name.into(), color, ping: None };
//! let beside = Beside {
//!     // Without the map: Terrain::guess(state, landscape).
//!     terrain: Terrain::from_map(map)?,
//!     // All players of the match, with the colours of the lobby.
//!     who: vec![who("Ann", [16, 96, 255]), who("Computer", [230, 30, 30])],
//!     among: None,
//! };
//! // Those at this screen. `player: None` watches.
//! let seats = vec![Seat { player: Some(0), name: "Ann".into() }];
//! let mut table = Table::new(gpu, format, &files, state, beside, seats, Options::recommended())?;
//! table.set_devices(wusel_input::devices::Devices::open(Default::default()));
//!
//! // With every event of the window: table.window_event(&event), and
//! // table.device_event(id, &event). With every picture:
//! table.mode(Mode { speed: 2.0, ..Mode::default() });
//! let notes = state.take_notes();
//! let (dt, part) = (1.0 / 60.0, 0.5);
//! for out in table.frame(state, &notes, dt, part, size) {
//!     match out {
//!         Out::Order { player, command } => {
//!             // At once here; in a network game after its way through the network.
//!             if let Err(why) = state.command(player, &command) {
//!                 table.refused(player, &command, why);
//!             }
//!         }
//!         Out::Sound(heard) => println!("{heard:?}"),
//!         _ => {}
//!     }
//! }
//! table.render(gpu, target, size, state);
//! # Ok(())
//! # }
//! ```
//!
//! # What the client has to know
//!
//! - **Notes** are those of all game frames since the last picture, in order
//!   and each once: anything that lends them, such as the news a match keeps.
//!   They become letters, sounds and the pages of a mission. Letters are not part of the state: save
//!   them with [`letters::Letters::list`] and give them back with
//!   [`letters::Letters::restore`].
//! - **Another state** (a savegame, a match that was put right again): call
//!   [`Table::reset`]. An older one is noticed without. Windows stay open;
//!   letters that are newer than the state go. For another map or other players
//!   make a new table and move the devices with [`Table::take_devices`].
//! - **Refused orders** are only explained if the client tells about them
//!   ([`Table::refused`]). Houses that cannot stand somewhere are not ordered
//!   in the first place.
//! - **The pointer** is painted by the table, one for each person; hide the
//!   system's ([`Table::hides_pointer`]) and move it when told ([`Out::Pointer`]).
//! - **Seats**: with one seat all devices are that person's. With several,
//!   people sit down by pressing a button; [`Out::Seat`] tells who came and who
//!   is gone. [`Table::set_seats`] adds and removes seats during a match.
//! - **Saving, volumes, music**: fill in [`Table::client`].
//! - **Missions** of the campaigns: their pages open by themselves for the
//!   player who has the mission, one after the other, and stand in the diary
//!   behind the note in the post office. With [`Options::pause_to_read`] the
//!   table asks for a pause meanwhile. The words come from the folder in
//!   [`Files`], or from [`Table::mission_texts`]. What to do when the mission is
//!   over is up to the client: the state's `mission.outcome` tells.
//! - While [`Table::is_typing`], keys are text. [`Table::entry`] says which field the keyboard on the
//!   screen of a phone is for.
//!
//! # What belongs to whom
//!
//! | Module | For |
//! |---|---|
//! | [`table`] | everybody at the screen; the only one a client needs |
//! | [`seat`] | one person: a view, the interface, the pointer, what keys do |
//! | [`shared`] | what several people use: a player's letters and fog, pictures |
//! | [`eyes`], [`doing`], [`terrain`], [`coming`] | from the state to a scene |
//! | [`answers`], [`letters`], [`mission`], [`names`] | from the state to the windows |
//! | [`orders`] | from the windows to commands |
//! | [`lesson`] | what a lesson has to do with the screen |
//! | [`solid`] | the land in 3D instead of the flat picture |
//! | [`sounds`], [`words`], [`keys`], [`options`], [`layout`], [`camera`] | as they say |
//!
//! Views of the same player share a scene and the pictures on the graphics
//! card. Of the land only a part is compared with the state in each game
//! frame, all of it once a second; what moves is only looked up near a view.
//!
//! # Differences from the original
//!
//! | What | Original | Here |
//! |---|---|---|
//! | Waiting carriers | yawn and read when the dice say so | the time and who they are decide, so that everybody sees the same and nothing has to be kept |
//! | Birds and the sea | sounds by chance | by chance as well, from a dice of its own that the rules do not know |
//! | Colours of players | eight | any; the eight have the original's shades, others are made from them |
//! | Cut grain | fades away | goes at once; the view cannot fade it yet |
//! | Fog | of one player | also that of allies, if the match has shared views |
//! | Which windows a road closes | all | all; it can also be begun without a window (option [`Options::quick_orders`]) |
//! | Diary of a mission | the task of the moment | the task, and below it everything that has happened |
//! | Pictures of the continents beside their texts | shown | only the text; the windows cannot show pictures from other files |
//! | More than two views | not possible | up to twelve, as near to 16:9 as they get |
//!
//! With [`Options::vanilla`] everything that makes playing easier is off;
//! what is in the table stays.

pub mod aid;
pub mod answers;
pub mod camera;
pub mod cheats;
pub mod coming;
pub mod doing;
pub mod eyes;
pub mod keys;
pub mod lesson;
pub use wusel_gpu::layout;
pub mod letters;
pub mod mission;
pub mod names;
pub mod options;
pub mod orders;
pub mod out;
mod overlay;
pub mod seat;
pub mod shared;
pub mod solid;
pub mod sounds;
pub mod table;
pub mod terrain;
pub mod words;

pub use answers::ClientInfo;
pub use cheats::{Cheat, Cheats};
pub use options::{Options, Style};
pub use out::{Heard, Out};
pub use seat::Seat;
pub use shared::{Mode, Who};
pub use solid::{Detail, Find, Solid};
pub use table::{Beside, Files, Table};
pub use terrain::Terrain;

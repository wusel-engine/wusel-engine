// SPDX-License-Identifier: GPL-3.0-or-later

//! Community maps and campaigns, and the data of free games such as
//! Widelands: a list of what there is, downloads **from the original pages**,
//! and what is installed. With every entry come its authors, its licence and a
//! link to its page. No window code; the texts for the player are made by the
//! interface.
//!
//! ```no_run
//! use std::path::Path;
//! use wusel_catalog::Language;
//! use wusel_library::{Config, Filter, Library, ListAddress, Preview, SortBy, State, find, sign};
//!
//! let mut config = Config::new(Path::new("the player's save folder"));
//! config.list = Some(ListAddress {
//!     url: "https://example.org/list/".into(),
//!     hosts: vec!["example.org".into()],
//! });
//! config.keys.extend(sign::key_from_text("the project's public key"));
//! let mut library = Library::start(config);
//!
//! // The player opens the page: ask for a newer list, at most once a day.
//! library.refresh(false);
//! // Every frame; draw again if it says true.
//! if library.poll() {
//!     let index = library.index();
//!     let filter = Filter { text: "atlantis".into(), ..Filter::default() };
//!     let installed = |e: &wusel_library::Entry| library.is_installed(&e.id);
//!     for i in find(&index.entries, &filter, SortBy::Title, false, Language::English, installed) {
//!         let e = &index.entries[i];
//!         let credits = e.credits();
//!         println!("{} by {:?}, {:?}", e.title.show(Language::English), credits.names(), credits.page);
//!         if let Preview::Ready(picture) = library.preview(&e.id, 160, 120) {
//!             assert_eq!(picture.rgba.len(), 160 * 120 * 4);
//!         }
//!         match library.state(&e.id) {
//!             State::Available => _ = library.download(&e.id),
//!             State::Loading { done, total } => println!("{done} of {total}"),
//!             State::OnlyOnPage => println!("open the page, then add the file"),
//!             _ => {}
//!         }
//!     }
//! }
//! // Installed maps, for the list of `wusel-catalog`.
//! let _folders = library.map_folders();
//! ```
//!
//! # Rules
//!
//! - Nothing is loaded before the player opens the list; a map only when the
//!   player asks for it, from the address of its author or site, one at a time
//!   from each site. We never offer copies of our own.
//! - An entry without a clear licence or a yes has no address: the interface
//!   opens its page in the browser, and [`Library::add_file`] takes the file
//!   the player loaded there and recognises it.
//! - The list is signed. A file must have the size and the hash that were
//!   checked for the list, and come from the names its source has.
//! - Archives: [`unpack`]. Nothing in them is ever started.
//! - Everything is prepared beside its place and moved there in one step.
//!
//! # On the disk
//!
//! | Folder | What |
//! |---|---|
//! | `library/<id>/<version>/` | a map or campaign and `entry.json` |
//! | `data/<id>/<version>/` | the data of a free game, `entry.json`, `SOURCE.txt` |
//! | `library/.list/` | the list, its signature, sketches, pictures |
//! | `library/.work/`, `data/.work/` | unfinished work and parts of downloads |

pub mod address;
pub mod campaign;
pub mod download;
pub mod entry;
mod error;
pub mod facts;
pub mod http;
pub mod index;
mod library;
mod list;
pub mod names;
mod preview;
pub mod sign;
pub mod sketch;
pub mod store;
pub mod unpack;
pub mod update;
pub mod widelands;

pub use entry::{Credits, Entry, Index, Kind, Licence, Permission, Source, Words};
pub use error::{Error, Foreign, Result};
pub use index::Trust;
pub use library::{Added, Config, Library, ListStatus, State, Versions};
pub use list::{Filter, SortBy, find};
pub use preview::Preview;
pub use store::{Folders, Installed, InstalledMap};
pub use update::ListAddress;

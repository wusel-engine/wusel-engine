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
//! # What the player hands over
//!
//! Most of what players have made comes without a word about its licence. The
//! program names it ([`known::all`]: one entry each in
//! `library/known-sources.toml`, no code needed) and opens its page; the player
//! loads it there and hands over the file or folder:
//!
//! ```no_run
//! # fn f(library: &mut wusel_library::Library) {
//! use wusel_library::Order;
//!
//! library.hand_over(Order { path: "campaign.7z".into(), source: None, copy: false });
//! // later, every frame
//! while let Some(added) = library.take_added() {
//!     match added.result {
//!         Ok(got) => println!("{:?}, {} maps", got.what, got.maps),
//!         Err(why) => println!("{}: {why}", added.path.display()),
//!     }
//! }
//! // What is here, from which source, how many maps, how large.
//! for h in library.holdings() {
//!     println!("{}: {} maps in {}", h.title, h.maps, h.folder.display());
//! }
//! # }
//! ```
//!
//! What it is, its contents say ([`recognise`]); its name only helps to guess the
//! source. Archives and single maps are copied; a folder stays where it is
//! and is looked at again at every start, unless `copy` is set. A game is only
//! recognised: its folder is the player's.
//!
//! # Rules
//!
//! - Nothing is loaded before the player opens the list; a map only when the
//!   player asks for it, from the address of its author or site, one at a time
//!   from each site. We never offer copies of our own.
//! - An entry without a clear licence or a yes has no address: the interface
//!   opens its page in the browser, and [`Library::add_file`] takes the file
//!   the player loaded there and recognises it.
//! - Collections with an index of their own: it is read from where they keep
//!   it, to look for a map and to see by its hash whether it is here
//!   ([`collections`]). An entry has the address of a file only if whoever
//!   published the collection for the authors said yes, and we checked the file.
//! - The list is signed. A file must have the size and the hash that were
//!   checked for the list, and come from the names its source has.
//! - Archives: [`unpack`]. Nothing in them is ever started.
//! - Everything is prepared beside its place and moved there in one step.
//!
//! # On the disk
//!
//! | Folder | What |
//! |---|---|
//! | `library/<id>/<version>/` | a map or campaign and `entry.json`; in the middle of the id is its source, or `own` for what the player handed over |
//! | `data/<id>/<version>/` | the data of a free game, `entry.json`, `SOURCE.txt` |
//! | `library/sources.json` | folders that are only watched, and what is switched off |
//! | `library/.list/` | the list, its signature, sketches, pictures, the indexes of collections |
//! | `library/.work/`, `data/.work/` | unfinished work and parts of downloads |

pub mod address;
pub mod campaign;
pub mod collections;
pub mod download;
pub mod entry;
mod error;
pub mod facts;
mod hand;
pub mod http;
pub mod index;
pub mod kept;
pub mod known;
mod library;
mod list;
pub mod names;
mod preview;
pub mod recognise;
pub mod sign;
pub mod sketch;
pub mod store;
mod there;
pub mod unpack;
pub mod update;
pub mod widelands;

pub use entry::{Credits, Entry, Index, Kind, Licence, Permission, Source, Words};
pub use error::{Error, Foreign, Result};
pub use index::Trust;
pub use hand::{Candidate, Got, HD_PARTS, Order, candidates};
pub use library::{Added, Config, Holding, Library, ListStatus, State, Versions};
pub use list::{Filter, SortBy, find};
pub use preview::Preview;
pub use store::{Folders, Installed, InstalledMap};
pub use there::fingerprint;
pub use update::ListAddress;

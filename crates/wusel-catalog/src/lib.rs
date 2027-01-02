// SPDX-License-Identifier: GPL-3.0-or-later

//! One list of every campaign and every map of all installed Settlers games,
//! for the main menu, the lobby and the map editor. Data only: no drawing, no
//! windows, no settings.
//!
//! ```no_run
//! use std::path::PathBuf;
//! use wusel_catalog::{campaigns, Filter, Language, MapList, Progress, Request, SortBy, find, preview};
//!
//! let language = Language::from_tag("de_DE.UTF-8").unwrap_or_default();
//! let saves = PathBuf::from("the player's save folder");
//!
//! // Campaigns. Those of a missing game are in the list too.
//! let (progress, _damage) = Progress::open(&saves);
//! for c in campaigns::all(language) {
//!     let open = progress.open_missions(&c);
//!     println!("{} ({})", c.title.show(language), if c.ready() { "ready" } else { "files missing" });
//!     for (m, open) in c.missions.iter().zip(open) {
//!         let won = progress.win(&c.id, &m.id).is_some();
//!         println!("  {} {open} {won}", m.title.show(language));
//!     }
//! }
//!
//! // Maps: read in the background, looked at once per frame.
//! let mut list = MapList::start(Request {
//!     own_folders: vec![PathBuf::from("the player's maps")],
//!     cache: Some(PathBuf::from("a cache folder")),
//!     ..Request::new(language)
//! });
//! while !list.done {
//!     if list.poll() {
//!         let filter = Filter { text: "insel".into(), ..Filter::default() };
//!         let _shown: Vec<usize> = find(&list.maps, &filter, SortBy::Name, false);
//!     }
//! }
//!
//! // A picture of a map: RGBA, and where the players start in it.
//! if let Some(path) = list.maps.iter().find_map(|m| m.path()) {
//!     let picture = preview(path, 512, 300).unwrap();
//!     assert_eq!(picture.rgba.len(), 512 * 300 * 4);
//! }
//! ```
//!
//! # More games and sources
//!
//! Nothing here is a closed list except [`GameId`](wusel_match::GameId), the
//! rules a map is played with. Campaign ids, `source`, `tribe` and `needs` are
//! plain texts. A new kind of map file is one more [`Format`] in
//! [`Request::formats`]; its campaigns are more [`campaigns::Campaign`] values
//! in the same list. Progress keeps entries it does not know.
//!
//! # Where this differs from the original menus
//!
//! | Original | Here |
//! |---|---|
//! | Settlers I: a mission is reached with its password | won missions open the next one; the password is the title |
//! | Settlers II: ten chapters, each opened by the one before | the same |
//! | Settlers II, world campaign: any continent can be chosen | the same (as in Return to the Roots; not compared with the original program) |
//! | Settlers IV: the Mission CD shows "conflict" and "settle" missions as one campaign | two, as in this engine so far, so that won missions keep their place |
//! | Settlers IV: "Great Campaigns" have one common name | one name of ours per tribe |

pub mod campaigns;
mod files;
mod format;
mod ground;
mod language;
mod layout;
mod maps;
pub mod messages;
pub mod numbers;
mod picture;
mod progress;
mod scan;
mod search;
mod texts;
mod walls;
pub mod worlds;

pub use campaigns::{Campaign, Mission};
pub use format::{FORMATS, Format, Head, format_of};
pub use ground::{Cell, Ground, Grid, Start, Surface};
pub use layout::Layout;
pub use language::Language;
pub use maps::{Description, Land, MapEntry, RandomMaps, What, describe, plain, random_maps};
pub use messages::Text;
pub use picture::{Picture, preview, whole};
pub use progress::{CampaignProgress, Damage, ORIGINAL_FILE, Progress, Win};
pub use scan::{MapList, Request, Stats};
pub use search::{Filter, SizeClass, SortBy, find, fold};
pub use texts::MissionTexts;
pub use walls::{Part, Sides, Walled, walled};

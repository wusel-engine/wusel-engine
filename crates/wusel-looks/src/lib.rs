// SPDX-License-Identifier: GPL-3.0-or-later

//! Looks: the graphics of one game for the economy of another. So far The Settlers IV and
//! The Settlers I for matches on the rules of The Settlers II, and The Settlers IV for those on
//! the rules of The Settlers III.
//!
//! No picture comes with this crate. Everything is read from the user's own
//! installation when it is needed, and changed at run time where the games
//! differ (snow on trees, silver armour, an empty bucket). The few things that
//! Settlers IV lacks are drawn by [`drawn`]; buildings that a game lacks are in the crate
//! `wusel-drawings`, and [`equals`] tells which one to take.
//!
//! ```no_run
//! use std::path::Path;
//! use wusel_formats_s2::content::{Building, Nation};
//! use wusel_formats_s2::terrain::Landscape;
//! use wusel_looks::equals::Tribe;
//! use wusel_looks::look::{BuildingInfo, Look, Moment, Parts};
//! use wusel_looks::s4::S4Look;
//!
//! # fn main() -> Result<(), Box<dyn std::error::Error>> {
//! // Every nation as the tribe that fits it, but the Romans as Trojans.
//! let folder = Path::new("the folder of Settlers IV");
//! let mut look = S4Look::open(folder, Landscape::Greenland, None)?;
//! look.set_tribe(Nation::Romans, Tribe::Trojan);
//!
//! let mill = BuildingInfo::new(Building::Mill, Nation::Romans);
//! let mut parts = Parts::default();
//! if look.building(&mill, Moment::default(), &mut parts) {
//!     for part in &parts.list {
//!         let _picture = look.image(part.picture);
//!         // Draw it at `part.at`, `part.scale` land pixels per picture pixel.
//!     }
//! }
//! # Ok(())
//! # }
//! ```
//!
//! In the view the look stands before the one of Settlers II, which answers
//! whatever this one leaves open:
//! `Looks::new(vec![Box::new(s4_look), Box::new(s2_look)])`.
//!
//! # Modules
//!
//! - [`equals`]: tables of what is the same in the games, and honest notes
//!   where nothing is. Without any graphics.
//! - [`look`]: the interface to the view, `wusel_view_s2`'s own.
//! - [`picture`]: filters and measures for decoded pictures, for all games.
//! - [`drawn`]: our own small drawings.
//! - [`s4`]: the look of Settlers IV.
//! - [`s4_for_s3`]: the same for matches on the rules of Settlers III, whose view has an
//!   interface of its own.
//! - [`s1`]: the look of Settlers I, also for its own matches.
//!
//! The look of Settlers III is to become a module `s3` beside them. Its tables are there
//! already.
//!
//! # Sizes
//!
//! Settlers IV draws everything about 2.2 times as large as Settlers II. One
//! of its pixels covers **half a land pixel**, for all things alike, so people
//! still fit through doors. At land zoom 2 its pictures have their own size.
//! Buildings too large for their site in Settlers II shrink further; the
//! limits and reasons are in [`s4::place`].

pub mod drawn;
pub mod equals;
pub mod picture;
pub mod s1;
pub mod s3_for_s4;
pub mod s4;
pub mod s4_for_s3;
pub use wusel_view_s2::look;

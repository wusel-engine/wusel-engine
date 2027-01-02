// SPDX-License-Identifier: GPL-3.0-or-later

//! Widelands to play: puts its rules (`wusel-wl`), its view (`wusel-view-wl`)
//! and the input (`wusel-input`) together with an interface like the
//! original's into something people sit down at, one to twelve at one screen.
//!
//! The client owns the window, the match, the network and the sound. A
//! [`Table`] gets the state of the running match with every picture and
//! answers with what the people at it want: orders for the rules, and things
//! for the client ([`Out`]). It never changes the state.
//!
//! | Module | What |
//! |---|---|
//! | [`table`] | everybody at the screen; the only one a client needs |
//! | [`seat`] | one person: a view, windows, the pointer, what keys do |
//! | [`pages`] | what is in each window, from the state to a tree of nodes |
//! | [`ask`] | what windows get to know, and words for it |
//! | [`node`], [`art`] | the parts windows are made of, pictures and letters |
//! | [`desk`], [`overlay`] | where windows are and how they look; names over buildings |
//! | [`act`], [`out`] | what controls do; what the client has to do |
//! | [`second`] | the same windows as in Settlers II, for those who play with its pictures |
//! | [`solid`] | the land in 3D instead of the flat picture, on maps of Settlers II |
//! | [`client`] | how things went over the time |
//! | [`asked`] | what the script of a match asks, and the answers |
//! | [`keys`], [`options`], [`camera`], [`window`] | as they say |
//!
//! Windows are made anew for every picture. Pictures and all words come from
//! the data files, so everything is in the player's language as far as
//! Widelands has been translated.
//!
//! # Differences from the original
//!
//! | What | Original | Here |
//! |---|---|---|
//! | Several people at one screen | not possible | up to twelve, each with windows of their own; interfaces are smaller or larger with the view |
//! | Controllers | not possible | the pointer jumps from control to control inside windows |
//! | Encyclopedia | pages written by scripts | made from the same texts and numbers, without the calculated performance of most sites |
//! | Soldiers in the attack window | sorted by hand or by number | the same |
//! | Soldiers on ships and their battles, notes pinned to the land | there | not yet |
//! | Names of the player's own warehouses | there | shown, not yet made |

pub mod act;
pub mod art;
pub mod ask;
pub mod asked;
pub mod camera;
pub mod client;
pub mod desk;
mod dress;
pub mod fingers;
pub mod guide;
pub mod keys;
pub mod node;
pub mod options;
pub mod out;
pub mod overlay;
pub mod pages;
pub mod seat;
pub mod second;
pub mod solid;
pub mod table;
pub mod told;
pub mod window;

pub use ask::{Mode, Who};
pub use asked::Asked;
pub use client::{Client, Count};
pub use options::Options;
pub use out::{Heard, Out};
pub use seat::Seat;
pub use solid::{Detail, Find, Solid};
pub use table::{Beside, Table};
pub use wusel_view_wl::second::MapLook;

// SPDX-License-Identifier: GPL-3.0-or-later

//! What computer players have in common, whoever wrote them: a toolbox, not a frame. Take
//! what fits and leave the rest. The players themselves are in crates of their own
//! (`wusel-ai-s2`), and how they get into a match is in `wusel_match::ai`.
//!
//! | For every game | |
//! |---|---|
//! | [`grid::Grid`] | the little the rest has to know about a map |
//! | [`ratings::Ratings`] | how good each place is for something, kept up to date bit by bit |
//! | [`sparse::Sparse`] | a value per place that takes memory only where there is something |
//! | [`search`] | the best or the first place around another one |
//! | [`jobs::Jobs`] | what is to be done, one after the other, with waiting |
//! | [`budget::Budget`] | how much to think in one tick |
//! | [`chance::Chance`] | chance that repeats itself |
//!
//! | For Settlers II | |
//! |---|---|
//! | [`s2::View`] | the questions: stock, soldiers, land, enemies. **The only way to what a person could not know** |
//! | [`s2::worth`] | what a node is worth to a woodcutter, a farm, a mine and so on |
//! | [`s2::roads`] | where new roads can go and what they are worth |
//!
//! # Rules
//!
//! The same match and the same seed must lead to the same orders: tests and tournaments depend
//! on it. So nothing here looks at a clock, and no order comes from a hash map. Floating point
//! is fine, a computer player runs on one machine only.

pub mod budget;
pub mod chance;
pub mod grid;
pub mod jobs;
pub mod ratings;
pub mod s2;
pub mod s3;
pub mod search;
pub mod sparse;

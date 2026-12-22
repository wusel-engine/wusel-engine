// SPDX-License-Identifier: GPL-3.0-or-later

//! Computer players that people make in the game. A mind is no program: a character (a few
//! numbers), a plan (stages with what they want) and rules (when … then …), all of it data that
//! can be edited, shared as text and sent along with a match.
//!
//! | Module | |
//! |---|---|
//! | [`words`] | The vocabulary: every question, action, trait, building, in six languages |
//! | [`recipe`] | What a mind is made of, as JSON and as text to share |
//! | [`mind`] | The thinking, and the two traits towards a game: eyes and hands |
//! | [`s4`], [`s2`] | Eyes and hands in Settlers IV and II |
//! | [`play`] | The computer player of a match (`wusel_match::ai`) |
//! | [`styles`] | The engine's own minds, to play against and to start from |
//! | [`preview`] | A match without a window, at full speed, to see what a mind does |
//! | [`store`] | The files of a player |
//!
//! # Another game
//!
//! Implement [`mind::Eyes`] and [`mind::Hands`] in a module of its own, add the game to
//! [`play::GAMES`] and to `games` of the words that make sense there. Eyes say only what the
//! player could know, or `None`; hands give orders that a person could give. Whatever a game
//! cannot do is [`words::Why::NotHere`].
//!
//! # Programs instead of recipes
//!
//! A script would be a third thing beside plan and rules: a text in the recipe (`"script"`; this
//! version keeps it as an unknown name), run by the [`mind::Mind`] after its rules with the same
//! eyes and hands. Its language needs no more than a function for [`mind::Eyes::answer`], one
//! for [`mind::Hands::act`] and one for each aim, limits for steps and memory in every thought,
//! and its variables in [`mind::Mind::memory`]. It would run at the host only, like everything
//! here, so it may be as slow or as clever as it likes without disturbing anybody's match.

pub mod mind;
pub mod play;
pub mod preview;
pub mod recipe;
pub mod s2;
pub mod s4;
pub mod store;
pub mod styles;
pub mod words;

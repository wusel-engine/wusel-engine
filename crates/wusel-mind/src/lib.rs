// SPDX-License-Identifier: GPL-3.0-or-later

//! Computer players that people make in the game. A mind needs no program: a character (a few
//! numbers), a plan (stages with what they want) and rules (when … then …), all of it data that
//! can be edited, shared as text and sent along with a match. Who wants more adds a script.
//!
//! | Module | |
//! |---|---|
//! | [`words`] | The vocabulary: every question, action, trait, building, in seven languages |
//! | [`recipe`] | What a mind is made of, as JSON and as text to share |
//! | [`script`] | A program beside plan and rules, in the language of maps and modes |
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
//! # Scripts
//!
//! A script is a third thing beside plan and rules: a text in the recipe, run by the
//! [`mind::Mind`] after its rules with the same eyes and hands. Whatever a new question or action
//! of [`words`] can do, a script can do with a row in [`script::ROWS`]. It runs at the host only,
//! like everything here, so nobody's match waits for it; versions before it keep the text and play
//! without it.

pub mod mind;
pub mod play;
pub mod preview;
pub mod recipe;
pub mod s2;
pub mod s4;
pub mod script;
pub mod store;
pub mod styles;
pub mod words;

// SPDX-License-Identifier: GPL-3.0-or-later

//! What the platform and the menu say to each other: what is to begin, questions to the player,
//! and what a launcher asked for.

use std::path::PathBuf;

/// What is to happen in place of the menu.
pub enum MenuAction {
    /// Begin a match on this machine.
    Launch(crate::launch::Launch),
    Load(PathBuf),
    /// A savegame of the player's elsewhere (its name there): fetch it, then load it.
    Download(String),
    /// Watch a replay.
    Watch(PathBuf),
    Exit,
}

/// A question to the player with a few answers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Question {
    /// Who asked (`Front::take_answer`).
    pub id: &'static str,
    pub title: String,
    pub text: String,
    pub choices: Vec<Choice>,
}

/// An answer of a question: its number, its label and the key and
/// controller button that choose it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Choice {
    pub answer: u8,
    pub label: String,
    pub key: QuestionKey,
    pub button: Option<crate::input::PadButton>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuestionKey {
    Enter,
    Esc,
    /// A letter (upper case).
    Char(char),
    None,
}

/// What a launcher (or an invitation) asked for at start.
#[derive(Clone, Debug)]
pub enum LaunchIntent {
    Join(crate::online::Target),
    Host,
    /// Watch a room as a spectator (the platform asks for it with the join).
    Watch(crate::online::Target),
}

// SPDX-License-Identifier: GPL-3.0-or-later

//! What the client has to do, as plain values.

use wusel_input::seat::SeatEvent;
use wusel_s2::commands::Command;
use wusel_ui_s2::game::Sound as SoundSettings;

#[derive(Clone, Debug, PartialEq)]
pub enum Out {
    /// `player` counts from 0, as in the state.
    Order { player: u8, command: Command },
    /// Somebody shows the others a node; `what`: [`wusel_input::action::Action::Ping`] and the
    /// like. Nothing for the rules.
    Signal { seat: usize, what: wusel_input::action::Action, at: (u16, u16) },
    /// The key for drawing is up again. While it is held there is a signal for every picture, with
    /// [`wusel_input::action::Action::Draw`].
    Drawn { seat: usize },
    /// One of the answers to what the player is asked: see [`crate::ClientInfo::asked`].
    /// `player` counts from 0.
    Answer { player: u8, question: u64, choice: u8 },
    /// One of the ways on from a lesson that is over: [`crate::ClientInfo::lesson`].
    Lesson(usize),
    /// Only where the match allows them. `player` counts from 0.
    Cheat { player: u8, cheat: crate::cheats::Cheat },
    /// Chat. The seat's name is that of its [`crate::Seat`].
    Say { seat: usize, text: String, team: bool },
    Pause(bool),
    /// Times the normal speed.
    Speed(f32),
    /// The next minute passes at once.
    SkipMinute,
    /// The name the player typed.
    Save(String),
    /// One of the names in [`crate::ClientInfo::saves`].
    Load(String),
    /// The client's page with all savegames; `load`: to load one.
    Saves { load: bool },
    /// Open the client's own settings.
    Settings,
    /// Show what is made of what: for this player (counted from 0), and from this kind of
    /// building, by its name in the rules.
    /// `area`: of the window (x, y, width and height), theirs who asked.
    /// `beside`: where in the window (x, y, width and height) the panel is that tells of this
    /// building; nothing there: it is not open.
    Chains { seat: usize, player: u8, house: Option<String>, area: [u32; 4], beside: [f32; 4] },
    /// Compare everybody in the match, over it.
    Standing,
    /// Open the panel for trying things in the match.
    TryThings,
    /// Everything one can look up, with what is on the screen now. Players count from 1 there.
    Help(Box<wusel_input::lookup::Asked>),
    /// Other pictures instead of the original's, or those again: with
    /// [`crate::Table::set_options`].
    SwitchLook,
    /// The next or the previous graphics at once, and all about the size of the interface: which of these actions.
    Display(wusel_input::action::Action),
    /// Everybody in the colours of friends and enemies, or in their own: with [`crate::Table::wear`].
    RelationColours,
    Fullscreen,
    Screenshot,
    /// Write to the makers of the program. `area`: of the window, theirs who asked.
    Report { player: Option<u8>, area: [u32; 4] },
    /// End the match, or this machine's part in it.
    Leave,
    /// The same, but the client asks first.
    AskToLeave,
    Sound(Heard),
    /// The player changed volumes, or switched sounds or music on or off.
    SoundSettings(SoundSettings),
    /// Play this piece of music; nothing: stop.
    Track(Option<usize>),
    /// Put the system's pointer here, in pixels of the window.
    Pointer { x: f32, y: f32 },
    /// What somebody did in one of the contexts of [`crate::Table::set_before`].
    Before { seat: usize, act: wusel_input::mapper::Act },
    /// What somebody did on what lies over their view ([`crate::Table::lay_over`]).
    Covered { seat: usize, done: wusel_input::cover::Done },
    /// Somebody joined or left, or a controller is gone or back.
    Seat { seat: usize, event: SeatEvent },
}

/// Something to be heard once.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Heard {
    /// Entry of `wusel_formats_s2::content::SOUND_ARCHIVE`.
    pub sound: usize,
    /// Node it comes from; nothing: from the interface.
    pub at: Option<(u16, u16)>,
    /// The seat whose view it is in or whose interface makes it.
    pub seat: usize,
    /// 0 to 1.
    pub volume: f32,
    /// -1 left to 1 right, on the whole screen.
    pub pan: f32,
}

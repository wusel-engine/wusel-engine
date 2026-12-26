// SPDX-License-Identifier: GPL-3.0-or-later

//! What the client has to do, as plain values.

use wusel_input::seat::SeatEvent;
use wusel_s3::command::Command;
use wusel_sound::Notice;
use wusel_ui_s3::game::Hearers;

#[derive(Clone, Debug, PartialEq)]
pub enum Out {
    /// `player` counts from 0, as in the state.
    Order { player: u8, command: Command },
    /// Somebody shows the others a point; `what`: [`wusel_input::action::Action::Ping`] and
    /// the like. Nothing for the rules.
    Signal { seat: usize, what: wusel_input::action::Action, at: (u16, u16) },
    /// The key for drawing is up again. While it is held there is a signal for every picture, with
    /// [`wusel_input::action::Action::Draw`].
    Drawn { seat: usize },
    /// One of the answers to what the player is asked: see [`crate::ClientInfo::asked`].
    Answer { player: u8, question: u64, choice: u8 },
    /// Chat. The seat's name is that of its [`crate::Seat`].
    Say { seat: usize, text: String, to: Hearers },
    Pause(bool),
    /// Times the normal speed.
    Speed(f32),
    /// The next minute at once. Only when nobody else plays along.
    SkipMinute,
    /// The name the player chose; nothing: the client finds one.
    Save(Option<String>),
    /// One of the names in [`crate::ClientInfo::saves`].
    Load(String),
    /// The client's page with all savegames; `load`: to load one.
    Saves { load: bool },
    /// What the bar over the land counts from now on; [`crate::ClientInfo::counters`] has it
    /// already.
    Counters(Vec<wusel_ui_s3::game::Counted>),
    /// The player wants to have these again some day: [`crate::ClientInfo::counter_keeper`].
    KeepCounters(Vec<wusel_ui_s3::game::Counted>),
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
    Fullscreen,
    Screenshot,
    /// Write to the makers of the program. `area`: of the window, theirs who asked.
    Report { player: Option<u8>, area: [u32; 4] },
    /// End the match, or this machine's part in it.
    Leave,
    /// The same, but the client asks first.
    AskToLeave,
    /// The player lost or won and watches on.
    KeepWatching,
    /// Something of the interface to be heard once: for `Speaker::notice`.
    /// What is to be heard on the map comes from [`crate::Table::heard`].
    Sound { seat: usize, notice: Notice },
    /// The player changed volumes: 0 to 100.
    Volumes { effects: u8, music: u8 },
    /// Put the system's pointer here, in pixels of the window.
    Pointer { x: f32, y: f32 },
    /// What somebody did in one of the contexts of [`crate::Table::set_before`].
    Before { seat: usize, act: wusel_input::mapper::Act },
    /// What somebody did on what lies over their view ([`crate::Table::lay_over`]).
    Covered { seat: usize, done: wusel_input::cover::Done },
    /// Somebody joined or left, or a controller is gone or back.
    Seat { seat: usize, event: SeatEvent },
}

// SPDX-License-Identifier: GPL-3.0-or-later

//! What the client has to do, as plain values.

use wusel_input::seat::SeatEvent;
use wusel_wl::Order;

#[derive(Clone, Debug, PartialEq)]
pub enum Out {
    /// `player` counts from 1, as in the state.
    Order { player: u8, order: Order },
    /// One of the answers to what the player is asked: see [`crate::Asked`].
    Answer { player: u8, question: u64, choice: u8 },
    /// Somebody shows the others a node; `what`: [`wusel_input::action::Action::Ping`] and the
    /// like. Nothing for the rules.
    Signal { seat: usize, what: wusel_input::action::Action, at: (u16, u16) },
    /// The key for drawing is up again. While it is held there is a signal for every picture, with
    /// [`wusel_input::action::Action::Draw`].
    Drawn { seat: usize },
    /// Chat. The seat's name is that of its [`crate::Seat`].
    Say { seat: usize, text: String, team: bool },
    Pause(bool),
    /// Times the normal speed.
    Speed(f32),
    /// The next minute passes at once.
    SkipMinute,
    /// Under a name that fits; the client makes one up.
    Save,
    /// The game saved last; the client may ask first ([`crate::Table::ask_to_load`]).
    Load,
    /// The answer was yes.
    LoadNow,
    /// The client's page with all savegames; `load`: to load one.
    Saves { load: bool },
    /// Open the client's own settings.
    Settings,
    /// Show what is made of what: for this player (counted from 1), and from this kind of
    /// building, by its name in the data.
    /// `area`: of the window (x, y, width and height), theirs who asked.
    /// `beside`: where in the window (x, y, width and height) the panel is that tells of this
    /// building; nothing there: it is not open.
    Chains { seat: usize, player: u8, house: Option<String>, area: [u32; 4], beside: [f32; 4] },
    /// Compare everybody in the match, over it.
    Standing,
    /// Open the panel for trying things in the match.
    TryThings,
    /// Everything one can look up, with what is on the screen now.
    Help(Box<wusel_input::lookup::Asked>),
    /// Other pictures, or back to its own ones; the client changes the options.
    SwitchLook,
    Fullscreen,
    Screenshot,
    /// Write to the makers of the program. `area`: of the window, theirs who asked.
    Report { player: Option<u8>, area: [u32; 4] },
    /// To be there when a later scenario asks for it.
    Keep { name: String, text: String },
    /// End the match, or this machine's part in it.
    Leave,
    /// The same, but the client asks first.
    AskToLeave,
    Sound(Heard),
    /// Put the system's pointer here, in pixels of the window.
    Pointer { x: f32, y: f32 },
    /// What somebody did in one of the contexts of [`crate::Table::set_before`].
    Before { seat: usize, act: wusel_input::mapper::Act },
    /// What somebody did on what lies over their view ([`crate::Table::lay_over`]).
    Covered { seat: usize, done: wusel_input::cover::Done },
    /// Somebody joined or left, or a controller is gone or back.
    Seat { seat: usize, event: SeatEvent },
}

/// Something that may be heard. Of the land's sounds not every one is: that depends on what was
/// heard before, see `wusel_sound::wl`.
#[derive(Clone, Debug, PartialEq)]
pub struct Heard {
    /// A file of the data without its ending and number, such as
    /// `sound/click`.
    pub sound: String,
    /// The seat whose view it is in or whose interface makes it.
    pub seat: usize,
    /// How likely it is heard, up to [`FULL`].
    pub priority: u16,
    /// It may be heard several times at once.
    pub several: bool,
    /// Not of the land: a click, a message.
    pub interface: bool,
    /// 0 to 1.
    pub volume: f32,
    /// -1 left to 1 right, on the whole screen.
    pub pan: f32,
}

pub use wusel_formats_wl::program::FULL;

impl Heard {
    /// A sound of the interface.
    pub fn plain(sound: &str, seat: usize) -> Heard {
        Heard { sound: sound.into(), seat, priority: FULL, several: true, interface: true, volume: 1.0, pan: 0.0 }
    }
}

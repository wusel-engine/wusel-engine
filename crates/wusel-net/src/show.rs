// SPDX-License-Identifier: GPL-3.0-or-later

//! A replay that several people watch together.
//!
//! The room is that of a match being arranged ([`crate::lobby`]), only that its set-up says
//! `Setup::show`: the same code, people and chat, and a match can begin in it and end in it again.
//!
//! - Everybody gets the replay from the host as a [`Film`]: how it begins, all orders and checksums.
//!   Every machine calculates the match for itself. The states that the recording has in between
//!   (large) are fetched one by one when somebody needs them.
//! - Shared are only the place in the replay, the speed and the pause: the host has the [`Clock`],
//!   the others ask it ([`Ask`]) and hear where it is ([`Now`]). Everybody follows it as fast as
//!   their machine can ([`follow`]); the clock keeps to the faster half of them.
//! - Where everybody looks is told now and then ([`Eye`]), so that others can look there too.
//!
//! A match that somebody plays alone is a replay of itself as well: [`Past`].
//! How they play on from it: [`crate::again`].
//!
//! [`Host`] and [`Guest`] are the two sides without any network or window; the lobby carries their
//! [`Word`]s.

mod clock;
mod film;
mod guest;
mod host;
mod past;
mod reel;
mod screen;

pub use clock::{Clock, ROW, SPEEDS, Step, USUAL, bound, follow, for_everybody, times};
pub use film::{Film, Shelf};
pub use guest::Guest;
pub use host::{Host, To};
pub use past::{Past, Present, Way};
pub use reel::Reel;
pub use screen::{Moved, Screen};

use serde::{Deserialize, Serialize};
use wusel_match::signals::Signal;

/// The number of the [`Film`] among the files a guest can ask for. All others are states, by their
/// tick (the film itself has the first one).
pub const FILM: u32 = 0;

/// The oldest protocol that can be in such a room. (26 would take the newer speeds for "as fast as it goes".)
pub const PROTOCOL: u32 = 27;

/// What host and guests tell each other ([`crate::msg::Msg::Show`]). New kinds go to the end.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum Word {
    /// Guest → host: so many parts of a file from this one on.
    Need { file: u32, from: u32, count: u32 },
    /// Host → guest: one of the `parts` of a file. 0: there is no such file.
    Part { file: u32, parts: u32, index: u32, data: Vec<u8> },
    /// Host → guests: where the replay is.
    Now(Now),
    /// Guest → host.
    Ask { local: u8, ask: Ask },
    /// Guest → host: the tick to be seen there; `None`: not ready, it reads or calculates.
    At(Option<u32>),
    /// Guest → host: where one of its people looks.
    Eye { local: u8, eye: Eye },
    /// Host → guests: how all others are doing.
    Others(Vec<Other>),
    /// Either way: somebody points at a place of the land.
    Point(Point),
}

/// What somebody wants. (Never "the other way round": two people who want the same at the same time
/// shall not undo it.)
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum Ask {
    Pause(bool),
    /// A number of [`SPEEDS`].
    Speed(u8),
    /// To this tick.
    Go(u32),
    /// Everybody chooses a settlement to play on with from here, or only watches again.
    Take(bool),
}

/// One of the people in the room: the machine's number and which of its people.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
pub struct Who {
    pub machine: u32,
    pub local: u8,
}

/// The last thing somebody did.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum Did {
    #[default]
    Nothing,
    Play,
    Pause,
    Speed,
    Jump,
    /// Wants to play on from here.
    Take,
}

/// Where the replay is, and why.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct Now {
    /// Goes up with everything somebody does.
    pub serial: u32,
    pub tick: u32,
    pub speed: u8,
    pub paused: bool,
    /// After a jump: it waits a moment for those who are not there yet.
    pub waits: bool,
    pub by: Who,
    pub did: Did,
}

/// Where somebody looks.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct Eye {
    /// What this player sees; 0: everything.
    pub view: u8,
    /// The middle of the picture, as the match counts its land for all (`Match::place_for_all`).
    pub at: [u16; 2],
    /// How much is seen: the side of a square as large as the picture, in pixels of the land. (The
    /// same on a small screen and on a large one.)
    pub wide: u16,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub struct Other {
    pub who: Who,
    /// `None`: nobody has heard yet.
    pub eye: Option<Eye>,
    /// So many ticks behind; `None`: not ready.
    pub behind: Option<u32>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub struct Point {
    pub who: Who,
    pub signal: Signal,
    /// As in [`Eye::at`].
    pub at: [u16; 2],
}

impl Point {
    /// The same with a signal that can be written: the newer ones cannot ([`Signal::orders`]).
    fn plain(self) -> Point {
        Point { signal: self.signal.plain(), ..self }
    }
}

/// So long after somebody's jump nobody else can jump: two who do it at the same moment would
/// only throw each other about.
pub const REST_MS: f32 = 1500.0;
/// After a jump the clock waits for everybody, but no longer than this.
pub const WAIT_MS: f32 = 2500.0;
/// The guests hear at least this often where the clock is.
const BEAT_MS: f32 = 1000.0;
/// Where people look and how far they are, at most this often.
const LOOK_MS: f32 = 250.0;

/// FNV-1a. It finds damage, no malice: whoever gives somebody a replay could give any.
pub fn checksum(data: &[u8]) -> u64 {
    wusel_threads::fnv::fnv(wusel_threads::fnv::START, data)
}

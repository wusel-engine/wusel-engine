// SPDX-License-Identifier: GPL-3.0-or-later

//! The sound of all games: Settlers I, II and III, and the base for Settlers IV.
//!
//! | Module | What |
//! |---|---|
//! | [`mixer`], [`desk`] | voices, groups, streams, fades; the output device, or none |
//! | [`decode`], [`cd`] | MP3 and Ogg files, audio tracks of a CD image, resampling |
//! | [`midi`], [`timbre`], [`fm`], [`own`] | MIDI with the sound of an AdLib card or of our own synthesizer |
//! | [`music`] | pieces of each game, lists, the jukebox |
//! | [`bank`] | the sound effects of each game |
//! | [`s1`], [`s2`], [`s3`] | tables: which action makes which sound when |
//! | [`ear`] | distance, left and right, several views |
//! | [`speaker`] | all of it behind one struct, for a program that shows matches |
//! | [`wl`] | the same for Widelands, whose sounds have names |
//! | [`wav`], [`spectrum`] | files and measurements, for tests and tools |
//!
//! ```no_run
//! use wusel_sound::ear::View;
//! use wusel_sound::speaker::{Heard, Settings, Speaker, What, World};
//! use wusel_sound::{Game, Notice, s2};
//!
//! let mut speaker = Speaker::new(Settings::default());
//! speaker.open(Game::S2, "path/to/the/game".as_ref());
//! speaker.music(Game::S2, None);
//! // when a match starts; the size only if the map goes on at its edges
//! let size = [64.0 * 56.0, 64.0 * 28.0];
//! speaker.world(1, World { sounds: Game::S2, size, volume: 1.0, paused: false });
//! // every frame: what is seen, and who does what there
//! let views = [View::new(1, [900.0, 500.0], [1280.0, 720.0])];
//! let woodcutter = Heard {
//!     world: 1,
//!     who: 17,
//!     at: [800.0, 450.0],
//!     what: What::S2(s2::Doing::Chop),
//!     progress: 0.25,
//! };
//! speaker.update(&views, &[woodcutter]);
//! // when a button is pressed
//! speaker.notice(Game::S2, Notice::Click, 0.5);
//! ```
//!
//! # Differences
//!
//! | Where | There | Here |
//! |---|---|---|
//! | Settlers II, sounds without a header | Return to the Roots guesses most rates | the rates in the History Edition's files, which hold the same recordings |
//! | Settlers II, end of an action | Return to the Roots cuts its sound off | it rings out |
//! | Settlers II, edge of the view | everything that is drawn is equally loud | the same, but fades within 48 pixels outside of the view |
//! | Settlers II, left and right | mono | mono; stereo as an option |
//! | Settlers II, equal sounds | three at a time | the same; those that begin in the same frame are one |
//! | Settlers II, music | Return to the Roots plays lists the player makes | the tracks of the CD if there is one, else the 14 pieces, one after the other |
//! | Settlers III, left and right | JSettlers mixes them up in the middle half of the screen | the right way round, and softer |
//! | Settlers III, speed | JSettlers plays at 20500 Hz | at the rate in the file (22050 Hz) |
//! | Settlers III, landscape | JSettlers looks at points of the map | chance decides by what the view contains ([`ear::Nature`]) |
//! | Settlers III, landscape | no limit | at most six equal sounds |
//! | Settlers III, mill | once per start | again every five seconds while it turns |
//! | Settlers III, geologist | chance in every frame, so more often on fast computers | every 1 to 7.5 seconds |
//! | Settlers III, order of the music | shuffled once per match | the same |
//! | Settlers III, music in the menu | none in JSettlers | tracks 11 and 12, which belong to no people (a guess) |
//! | Settlers I, when a sound is played | not known | as in Settlers II |
//! | AdLib card | 9 or 18 voices, mono or three positions | up to 64 voices, any position |
//!
//! Not supported: music in Ogg files (Ultimate Collection of Settlers III).

pub mod bank;
pub mod cd;
pub mod decode;
pub mod desk;
pub mod device;
pub mod ear;
pub mod fm;
pub mod midi;
pub mod mixer;
pub mod music;
pub mod own;
pub mod s1;
pub mod s2;
pub mod s3;
pub mod signal;
pub mod speaker;
pub mod spectrum;
pub mod timbre;
pub mod wav;
pub mod wl;

use std::path::{Path, PathBuf};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("I/O error on {path}: {source}")]
    Io { path: PathBuf, source: std::io::Error },
    #[error("invalid data: {0}")]
    Invalid(String),
    #[error("sound output: {0}")]
    Device(String),
    #[error(transparent)]
    S1(#[from] wusel_formats_s1::Error),
    #[error(transparent)]
    S2(#[from] wusel_formats_s2::Error),
    #[error(transparent)]
    S3(#[from] wusel_formats_s3::Error),
    #[error(transparent)]
    S4(#[from] wusel_formats::Error),
}

pub type Result<T> = std::result::Result<T, Error>;

/// Whose sounds and music.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Game {
    S1,
    S2,
    S3,
    /// Only what is heard of somebody's work, for players of other games who look like a tribe
    /// of Settlers IV.
    S4,
}

/// A sound of a game: its number there and how loud it is, 0 to 1, by chance between the
/// two.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sound {
    pub number: u16,
    pub volume: [f32; 2],
}

impl Sound {
    /// `volume` from 0 to 255.
    pub fn new(number: u16, volume: f32) -> Self {
        Self { number, volume: [volume / 255.0; 2] }
    }

    pub fn full(number: u16) -> Self {
        Self { number, volume: [1.0; 2] }
    }
}

/// What the interface tells the player with a sound.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Notice {
    Click,
    /// A window is folded or unfolded,
    Fold,
    /// or pinned.
    Pin,
    /// A message has come.
    Message,
    /// A military building has its first soldiers.
    Occupied,
    Attacked,
    /// It cannot be done here.
    Refused,
}

impl Notice {
    pub const ALL: [Self; 7] = [
        Self::Click,
        Self::Fold,
        Self::Pin,
        Self::Message,
        Self::Occupied,
        Self::Attacked,
        Self::Refused,
    ];
}

pub(crate) fn io(path: &Path, source: std::io::Error) -> Error {
    Error::Io { path: path.to_owned(), source }
}

pub(crate) fn read_file(path: &Path) -> Result<Vec<u8>> {
    std::fs::read(path).map_err(|e| io(path, e))
}

/// Random numbers for variants, pauses and titles (xorshift64*).
#[derive(Debug, Clone)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Self(seed | 1)
    }

    /// Different at every start.
    pub fn from_time() -> Self {
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
        Self::new(now.map_or(1, |d| d.as_nanos() as u64))
    }

    pub fn next_u32(&mut self) -> u32 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        (self.0.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 32) as u32
    }

    /// 0 to `n` - 1; 0 for 0.
    pub fn below(&mut self, n: u32) -> u32 {
        if n == 0 { 0 } else { self.next_u32() % n }
    }

    /// 0 to 1.
    pub fn unit(&mut self) -> f32 {
        self.next_u32() as f32 / u32::MAX as f32
    }
}

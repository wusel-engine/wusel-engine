// SPDX-License-Identifier: GPL-3.0-or-later
//! The compression of the chunks in Settlers IV maps and savegames, reader and writer.
//!
//! ```
//! let text = b"build, build, build, build!";
//! let packed = wusel_lzhl::compress(text);
//! let back = wusel_lzhl::decompress(&packed, text.len(), Default::default()).unwrap();
//! assert_eq!(back, text);
//! ```
//!
//! # The format
//!
//! Single bytes and matches ("copy 4 to 521 bytes from at most 65535 bytes back") are written
//! as symbols of 4 to 12 bits, the highest bit first. Frequent symbols get short codes. The
//! codes are not in the data: both sides count the symbols, and when the writer sends a
//! rebuild symbol, both sort their symbols by these counts. Only the widths of the 16 code
//! groups follow in the data.
//!
//! The data is one or more blocks. Each ends with an end symbol and is filled up to a whole
//! byte. Codes, counts and the bytes that matches refer to carry over to the next block.
//!
//! # What the original game expects
//!
//! [`compress`] stays within what the original game writes itself:
//!
//! | | |
//! |---|---|
//! | Block | 4,000,000 bytes of input, the last one shorter |
//! | Match | 4 to 521 bytes, 1 to 65534 back, never before the start of the data |
//! | Rebuild | after 4096 symbols, so that all counts fit into 16 bits |
//! | Code groups | 0 to 8 bits wide, never narrower than the one before, a place for every symbol |
//!
//! Limits on the content of a chunk are up to whoever writes the map. Two matter here: the map
//! list of the original game cannot read chunks that are stored without compression, and it
//! unpacks into a buffer of 262,168 bytes.
//!
//! # Differences to the original
//!
//! | | |
//! |---|---|
//! | Matches before the start of the data | [`decompress`] gives zeros. A few original previews contain such matches |
//! | Damaged data | an error, also for missing bytes at the end and for extra ones |
//! | Code group widths | [`compress`] chooses the best ones for the symbols that follow, so its data is smaller |

mod decode;
mod encode;
mod tables;

pub use decode::{decompress, decompress_lossy};
pub use encode::compress;

/// What [`decompress`] accepts from files that nobody has checked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// Largest unpacked size. It is checked before any memory is allocated, as is whether the
    /// packed data can hold that much at all.
    pub max_output: usize,
    /// Table rebuilds take much longer than other symbols. The original writer uses one per
    /// 4096 symbols.
    pub max_rebuilds: usize,
}

impl Default for Limits {
    /// 64 MiB, and rebuilds for four times as many symbols.
    fn default() -> Self {
        Limits { max_output: 64 << 20, max_rebuilds: 1 << 16 }
    }
}

/// Why data could not be unpacked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum Error {
    #[error("unpacked size of {expected} bytes, but at most {limit} are allowed or possible")]
    TooLarge { expected: usize, limit: usize },
    #[error("the packed data ends in the middle of a block")]
    Truncated,
    #[error("the packed data contains an unknown code")]
    BadCode,
    #[error("the packed data contains a code group of more than 8 bits")]
    BadWidths,
    #[error("the packed data contains a match without distance")]
    BadDistance,
    #[error("the packed data contains more than {limit} table rebuilds")]
    TooManyRebuilds { limit: usize },
    #[error("the packed data holds more than the expected {expected} bytes")]
    TooLong { expected: usize },
    #[error("the packed data holds {got} bytes instead of {expected}")]
    TooShort { expected: usize, got: usize },
}

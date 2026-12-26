// SPDX-License-Identifier: GPL-3.0-or-later

//! What can go wrong, as the interface has to tell it apart. The words here
//! are for the log; the interface has its own.

/// What an archive is if it is none of ours.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Foreign {
    /// A program or an archive that unpacks itself. Never started.
    Program,
    Rar,
    SevenZip,
    /// A setup program, but one we do not know how to read.
    Setup,
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Error {
    // ---- the network ----
    /// No network, or the site does not answer. Trying again goes on where it
    /// stopped if the site can do that.
    #[error("no connection to {host}: {why}")]
    NoConnection { host: String, why: String },
    /// The site asks us to wait: too many downloads, or it is being repaired.
    #[error("{host} asks to try again later")]
    Later { host: String, seconds: Option<u32> },
    /// The file is no longer at its address. The page may know more.
    #[error("no longer at its address")]
    Gone,
    /// The site does not give us the file.
    #[error("the site answered {0}")]
    Refused(u16),
    /// The address, or one it sends us on to, is not on the list of its source.
    #[error("address not allowed: {0}")]
    Address(String),
    /// Not the file that was checked for the list: the map was changed on its
    /// page. Nothing was opened or installed.
    #[error("the file is not the one in the list")]
    Changed,

    // ---- the file ----
    #[error("too large")]
    TooLarge,
    /// The player has to unpack it themselves.
    #[error("an archive we do not unpack: {0:?}")]
    ForeignArchive(Foreign),
    /// It is in several files, and this one is not beside it.
    #[error("a part is missing: {0}")]
    Part(String),
    #[error("the archive needs a password")]
    Encrypted,
    #[error("the archive is damaged: {0}")]
    BrokenArchive(String),
    /// It tries to write outside its folder, holds links, or is a trap.
    #[error("the archive is not safe: {0}")]
    UnsafeArchive(String),
    #[error("no map in it")]
    NoMap,
    #[error("not a map we can read: {0}")]
    NotAMap(String),
    /// A saved game of the original with a program inside, not a map.
    #[error("a saved game, not a map")]
    SavedGame,

    /// Neither a game nor maps nor anything else we know.
    #[error("nothing we know")]
    Unknown,
    /// An add-on for Widelands without maps.
    #[error("an add-on we cannot use yet")]
    AddOn,
    /// A folder of our own, or one we watch already.
    #[error("already here")]
    AlreadyHere,

    // ---- the list ----
    #[error("the list is damaged: {0}")]
    BrokenList(String),
    /// Not signed by the project.
    #[error("the signature of the list is wrong")]
    Signature,
    /// This game is too old for the list.
    #[error("the list needs a newer version of the game")]
    NewerList,
    /// The server gave a list older than the one we have.
    #[error("the list is older than ours")]
    OlderList,
    /// The entry has no address, or left the list.
    #[error("only on its page")]
    OnlyOnPage,

    // ---- this computer ----
    #[error("the disk is full")]
    DiskFull,
    #[error("cannot write: {0}")]
    Disk(String),
    /// Another running game is loading the same file.
    #[error("another game is loading it")]
    Busy,
    /// The player stopped it.
    #[error("stopped")]
    Stopped,
}

pub type Result<T> = std::result::Result<T, Error>;

impl From<std::io::Error> for Error {
    /// For files. What comes from the network is turned into its own errors
    /// where it is read.
    fn from(e: std::io::Error) -> Self {
        match e.kind() {
            std::io::ErrorKind::StorageFull | std::io::ErrorKind::QuotaExceeded => Error::DiskFull,
            _ => Error::Disk(e.to_string()),
        }
    }
}

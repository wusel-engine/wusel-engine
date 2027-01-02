// SPDX-License-Identifier: GPL-3.0-or-later

//! The pictures that are only seen when games are mixed: the figures of [`crate::people`] and the
//! [`large`](crate::large) houses. They are in the program, or (feature `pack`) in a pack that is loaded when
//! somebody begins to mix. What they are, how large and where they stand is in the program either
//! way; whoever has not got the pack sees something else of the game in their place.
//!
//! [`there`] says whether they can be shown. Asking it while they are missing is what makes them
//! [`wanted`]. `art/on-demand.py` makes the pack.

use crate::{Pixels, decode};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{OnceLock, PoisonError, RwLock};

/// The pack with the pictures of this program. Counts up with every picture in it that is new or
/// has changed.
pub const NUMBER: u32 = 1;

/// Has the number of a pack in it.
const MARK: &str = "number.txt";

static FOLDER: RwLock<Option<PathBuf>> = RwLock::new(None);
static WANTED: AtomicBool = AtomicBool::new(false);

/// A file that may be in the pack.
pub(crate) enum File {
    Here(&'static [u8]),
    /// Its path in the pack, the same as in this crate.
    #[cfg_attr(not(any(test, feature = "pack")), allow(dead_code))]
    Pack(&'static str),
}

/// The file with this path in the crate.
#[cfg(not(feature = "pack"))]
macro_rules! packed {
    ($path:literal) => {
        $crate::pack::File::Here(include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/", $path)))
    };
}
#[cfg(feature = "pack")]
macro_rules! packed {
    ($path:literal) => {
        $crate::pack::File::Pack($path)
    };
}
pub(crate) use packed;

impl File {
    pub(crate) fn read(&self) -> Option<Pixels> {
        match self {
            File::Here(bytes) => decode(bytes).ok(),
            File::Pack(path) => decode(&std::fs::read(folder()?.join(path)).ok()?).ok(),
        }
    }

    /// Decodes it into `kept` when it is first needed. While the pack is missing it is empty, and
    /// nothing is kept.
    pub(crate) fn once<'a>(&self, kept: &'a OnceLock<Pixels>) -> &'a Pixels {
        static NONE: Pixels = Pixels { width: 0, height: 0, rgba: Vec::new() };
        if kept.get().is_none() && matches!(self, File::Pack(_)) && folder().is_none() {
            return &NONE;
        }
        kept.get_or_init(|| self.read().unwrap_or_else(|| NONE.clone()))
    }
}

/// For trying a pack, and for tests: the folder in `WUSEL_DRAWINGS`. Programs for developers find the pictures
/// among the sources without it.
fn sources() -> Option<&'static Path> {
    static SOURCES: OnceLock<Option<PathBuf>> = OnceLock::new();
    let find = || {
        let named = std::env::var_os("WUSEL_DRAWINGS").map(PathBuf::from);
        named.or_else(|| cfg!(any(debug_assertions, test)).then(|| env!("CARGO_MANIFEST_DIR").into())).filter(|f| f.join("people").is_dir())
    };
    SOURCES.get_or_init(find).as_deref()
}

fn folder() -> Option<PathBuf> {
    let handed = FOLDER.read().unwrap_or_else(PoisonError::into_inner).clone();
    handed.or_else(|| sources().map(Path::to_path_buf))
}

/// Whether the pictures can be shown. If not, they are [`wanted`] from now on.
pub fn there() -> bool {
    let there = cfg!(not(feature = "pack")) || FOLDER.read().unwrap_or_else(PoisonError::into_inner).is_some() || sources().is_some();
    if !there {
        WANTED.store(true, Relaxed);
    }
    there
}

/// Somebody would have seen them since this was last asked, but they are missing.
pub fn wanted() -> bool {
    WANTED.swap(false, Relaxed)
}

/// Folders with packs: the first one with the pictures of this program is taken.
pub fn use_folders(handed: &[PathBuf]) {
    let found = handed.iter().find(|f| fits(f)).cloned();
    *FOLDER.write().unwrap_or_else(PoisonError::into_inner) = found;
}

fn fits(folder: &Path) -> bool {
    std::fs::read_to_string(folder.join(MARK)).is_ok_and(|n| n.trim().parse() == Ok(NUMBER))
}

#[cfg(test)]
mod tests {
    use super::*;

    const ONE: &str = "people/s3-roman/cart-empty.png";

    /// Every file of the tables lies in the crate, where the pack is made from: also when it is
    /// not built in.
    #[test]
    fn a_pack_shows_the_same() {
        let (kept, built_in) = (OnceLock::new(), include_bytes!("../people/s3-roman/cart-empty.png"));
        let (ours, packed) = (File::Here(built_in), File::Pack(ONE));
        let seen = packed.once(&kept);
        assert!(seen.width > 0);
        assert_eq!(Some(seen), ours.read().as_ref());
        assert!(File::Pack("people/nobody.png").read().is_none());
        assert!(there() && !wanted());
    }

    #[test]
    fn only_a_pack_of_this_program_is_taken() {
        let folder = std::env::temp_dir().join(format!("wusel-drawings-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        assert!(!fits(&folder));
        for (text, yes) in [(NUMBER.to_string(), true), (format!("{NUMBER}\n"), true), ((NUMBER + 1).to_string(), false), ("".into(), false)] {
            std::fs::write(folder.join(MARK), &text).unwrap();
            assert_eq!(fits(&folder), yes, "{text:?}");
        }
        std::fs::remove_dir_all(&folder).unwrap();
    }
}

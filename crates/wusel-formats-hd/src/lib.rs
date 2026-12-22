//! Reads the community HD graphics that some players have in their own
//! installation of Settlers IV (`Plugins/HDPatch`), so that the engine can
//! draw them instead of the original pictures.
//!
//! Only data files are read: picture sheets, archives and settings. The
//! pictures belong to their makers. Nothing here copies them anywhere, and
//! none may be put into this repository or into a release.
//!
//! # From the folder to the screen
//!
//! ```no_run
//! use wusel_formats::gfx::GfxFile;
//! use wusel_formats_hd::{folder::{HdFolder, Size}, sprites::Sprites};
//!
//! # fn main() -> Result<(), Box<dyn std::error::Error>> {
//! let game = wusel_formats::install::find().ok_or("no installation")?;
//! let hd = HdFolder::find(&game).ok_or("no HD graphics")?;
//! let romans = GfxFile::open(&game.join("Gfx"), 20)?;
//! let sprites = Sprites::open(&hd, Size::Lite, &romans, None)?;
//! // the HD version of picture 300, at full, half and quarter size
//! if let Some(s) = sprites.load(300, 3)? {
//!     let blocks = s.levels[0].blocks(); // BC3, for the graphics card
//!     let (offset, size) = (s.place.offset, s.place.size); // game pixels
//!     let rgba = s.picture(Some([240, 21, 21]))?; // or RGBA, player colour applied
//! }
//! # Ok(())
//! # }
//! ```
//!
//! # What there is
//!
//! | Sets | Form | Module |
//! |---|---|---|
//! | figures, buildings, objects, effects (3 to 37) | sheets of up to 4096×4096, two sizes | [`sheet`], [`sprites`] |
//! | the same with `-m` | masks for the player's colour | [`mask`] |
//! | 2 with `Old`, `Orig`, `SnowOrig` | the ground's 44 pages | [`ground`] |
//! | 0, 1, 9, 18, 19, 28, 29, 39, 40, 100 | interface pictures in archives | [`pak`] |
//!
//! - Pictures have the numbers of the original sets. [`place`] says where each
//!   goes, and corrects the one set whose numbers are shifted.
//! - [`folder::Size::Full`] has twice the original's detail,
//!   [`folder::Size::Lite`] mostly the original's.
//! - The changed `.gfx` files in the folder's `gfx` are not better pictures:
//!   they are the originals with a marker written over the first pixels of
//!   each. They are of no use here.
//!
//! The program `hd-inspect` lists, checks and exports.

pub mod compare;
pub mod dds;
pub mod folder;
pub mod ground;
pub mod mask;
pub mod pak;
pub mod picture;
pub mod place;
pub mod settings;
pub mod sheet;
pub mod sprites;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{path}: {source}")]
    Io {
        path: std::path::PathBuf,
        source: std::io::Error,
    },
    #[error("invalid data: {0}")]
    Invalid(String),
}

pub type Result<T> = std::result::Result<T, Error>;

fn read_file(path: &std::path::Path) -> Result<Vec<u8>> {
    std::fs::read(path).map_err(|source| Error::Io {
        path: path.to_owned(),
        source,
    })
}

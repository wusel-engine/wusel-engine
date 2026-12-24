// SPDX-License-Identifier: GPL-3.0-or-later

//! Pictures of single things for menus and help pages: a building of a tribe as it stands on
//! the map, but alone, without its shadow and without a graphics card. Everything is read from
//! the player's own installations.
//!
//! ```no_run
//! use wusel_match::{GameId, setup::Tribe};
//! use wusel_portraits::{Portraits, Thing};
//!
//! let mut portraits = Portraits::default();
//! let vikings = Tribe { game: GameId::S4, number: 1 };
//! if let Some(mill) = portraits.get(vikings, &Thing::Building("BUILDING_MILL".into())) {
//!     let _icon = mill.framed(240, 160);
//! }
//! portraits.close();
//! ```
//!
//! The first picture of a game opens its files, which takes a moment, and they stay open until
//! [`Portraits::close`]: ask on a thread, and close when nobody asks any more. A game that is
//! not installed has no pictures, which is no error.

mod picture;
mod s1;
mod s2;
mod s3;
mod s4;
mod wl;

pub use picture::Portrait;
use std::path::{Path, PathBuf};
use wusel_match::setup::Tribe;
use wusel_match::{GameId, files};

/// What to show. The names are those of the rules, as in `wusel_stats::Stat::of`
/// (`BUILDING_MILL` in Settlers IV, `MILL` in III, `Mill` in II and I); in Widelands those of
/// its files (`barbarians_well`).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Thing {
    /// The building that is most typical of the tribe.
    Tribe,
    Building(String),
}

/// The pictures of one game.
trait Source: Send {
    /// `tribe`: the game's own number.
    fn building(&self, tribe: u8, name: &str) -> Option<Portrait>;

    /// The name of the building that is typical of a tribe.
    fn typical(&self, tribe: u8) -> String;
}

/// Opens the games' files when they are needed.
pub struct Portraits {
    /// Of flags, clothes and whatever else shows whose something is.
    pub color: [u8; 3],
    /// With the folder they came from. `None`: it cannot be read, which is said once.
    open: Vec<(GameId, PathBuf, Option<Box<dyn Source>>)>,
}

impl Default for Portraits {
    fn default() -> Self {
        Self { color: [200, 40, 32], open: Vec::new() }
    }
}

impl Portraits {
    /// `None`: the game is not installed, or has no picture of it. A tribe that another game has
    /// adopted is shown as at home.
    pub fn get(&mut self, tribe: Tribe, thing: &Thing) -> Option<Portrait> {
        let home = tribe.home();
        let folder = files::folder(home.game)?;
        let source = self.source(home.game, folder)?;
        match thing {
            Thing::Tribe => source.building(home.number, &source.typical(home.number)),
            Thing::Building(name) => source.building(home.number, name),
        }
    }

    /// Files are open.
    pub fn is_open(&self) -> bool {
        !self.open.is_empty()
    }

    /// Closes all files.
    pub fn close(&mut self) {
        self.open.clear();
    }

    fn source(&mut self, game: GameId, folder: PathBuf) -> Option<&dyn Source> {
        // (the player may have chosen another folder since)
        let at = match self.open.iter().position(|o| o.0 == game && o.1 == folder) {
            Some(at) => at,
            None => {
                let source = open(game, &folder, self.color);
                let source = source.map_err(|e| log::warn!("no pictures of {}: {e}", game.title())).ok();
                self.open.retain(|o| o.0 != game);
                self.open.push((game, folder, source));
                self.open.len() - 1
            }
        };
        self.open[at].2.as_deref()
    }
}

fn open(game: GameId, folder: &Path, color: [u8; 3]) -> Result<Box<dyn Source>, String> {
    Ok(match game {
        GameId::S1 => Box::new(s1::First::open(folder, color)?),
        GameId::S2 => Box::new(s2::Second::open(folder, color)?),
        GameId::S3 => Box::new(s3::Third::open(folder, color)?),
        GameId::S4 => Box::new(s4::Fourth::open(folder, color)?),
        GameId::Wl => Box::new(wl::Widelands::open(folder, color)?),
    })
}

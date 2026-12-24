// SPDX-License-Identifier: GPL-3.0-or-later

//! Pictures of single things for menus and help pages: a building, a settler or a good of a tribe
//! as it is seen on the map, but alone, without its shadow and without a graphics card. Everything
//! is read from the player's own installations; what a game does not have for one of its tribes
//! comes from our own drawings (`wusel-drawings`).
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
//! // whoever has some
//! let _mead = portraits.find(GameId::S4, None, &Thing::Good("GOOD_MEAD".into()));
//! portraits.close();
//! ```
//!
//! The first picture of a game opens its files, which takes a moment, and they stay open until
//! [`Portraits::close`]: ask on a thread, and close when nobody asks any more. A game that is
//! not installed has no pictures, which is no error.

mod dressed;
mod drawn;
mod guests;
mod picture;
mod s1;
mod s2;
mod s3;
mod s4;
mod wl;

pub use picture::Portrait;
use std::path::{Path, PathBuf};
use wusel_match::setup::{DARK_TRIBE, Tribe};
use wusel_match::{GameId, files};

/// What to show. The names are those of the rules, as in `wusel_stats::Stat::of`
/// (`BUILDING_MILL` in Settlers IV, `MILL` in III, `Mill` in II and I); in Widelands those of
/// its files (`barbarians_well`, `barbarians_brewer`, `log`).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Thing {
    /// The building that is most typical of the tribe.
    Tribe,
    Building(String),
    /// Settlers, animals, machines and ships.
    Unit(String),
    Good(String),
}

/// Whose thing it is.
#[derive(Debug, Clone, Copy)]
struct Who {
    /// By the numbers of the game whose rules it lives by, which has given the thing its name.
    tribe: Tribe,
    /// Its number at home, in the game whose pictures these are.
    home: u8,
}

impl Who {
    /// Lives by the rules of another game than its own.
    fn is_guest(self) -> bool {
        self.tribe.is_adopted()
    }
}

/// The pictures of one game. `None`: the tribe does not have such a thing, or nobody has a
/// picture of it.
trait Source: Send {
    fn building(&mut self, who: Who, name: &str) -> Option<Portrait>;
    fn unit(&mut self, who: Who, name: &str) -> Option<Portrait>;
    fn good(&mut self, who: Who, name: &str) -> Option<Portrait>;

    /// The building that is typical of a tribe of this game.
    fn typical(&self, tribe: u8) -> String;
}

/// Opens the games' files when they are needed.
pub struct Portraits {
    /// Of flags, clothes and whatever else shows whose something is.
    pub color: [u8; 3],
    /// With the folder they came from. `None`: it cannot be read, which is said once.
    open: Vec<(GameId, PathBuf, Option<Box<dyn Source>>)>,
    /// The same in the pictures of Settlers IV.
    dressed: Vec<(GameId, Option<Box<dyn Source>>)>,
}

impl Default for Portraits {
    fn default() -> Self {
        Self { color: [200, 40, 32], open: Vec::new(), dressed: Vec::new() }
    }
}

impl Portraits {
    /// `None`: the game is not installed, or the tribe has no such thing. A tribe that another
    /// game has adopted has the pictures of its home.
    pub fn get(&mut self, tribe: Tribe, thing: &Thing) -> Option<Portrait> {
        let home = tribe.home();
        let folder = files::folder(home.game)?;
        let source = self.source(home.game, folder)?;
        let who = Who { tribe, home: home.number };
        match thing {
            Thing::Tribe => {
                let name = source.typical(home.number);
                source.building(Who { tribe: home, ..who }, &name)
            }
            Thing::Building(name) => source.building(who, name),
            Thing::Unit(name) => source.unit(who, name),
            Thing::Good(name) => source.good(who, name),
        }
    }

    /// The same for whoever has it: the tribe with this number, or else the first one of the game
    /// that does, its own before those it has adopted.
    pub fn find(&mut self, game: GameId, tribe: Option<u8>, thing: &Thing) -> Option<Portrait> {
        let dark = (game == GameId::S4).then_some(DARK_TRIBE.number);
        let own = game.tribes().iter().copied().chain(dark);
        let all: Vec<u8> = own.chain(game.adopted().iter().map(|a| a.0)).collect();
        let others = all.iter().copied().filter(|n| Some(*n) != tribe);
        let mut order = tribe.filter(|t| all.contains(t)).into_iter().chain(others);
        order.find_map(|number| self.get(Tribe { game, number }, thing))
    }

    /// The same in the pictures of Settlers IV, if whoever plays with them sees them there: for
    /// things of II and III. `None`: they look as always.
    pub fn dressed(&mut self, tribe: Tribe, thing: &Thing) -> Option<Portrait> {
        if tribe.is_adopted() || !matches!(tribe.game, GameId::S2 | GameId::S3) {
            return None;
        }
        let at = match self.dressed.iter().position(|d| d.0 == tribe.game) {
            Some(at) => at,
            None => {
                let (own, four) = (files::folder(tribe.game)?, files::folder(GameId::S4)?);
                let source: Result<Box<dyn Source>, String> = match tribe.game {
                    GameId::S2 => dressed::second(&four, self.color).map(|s| Box::new(s) as _),
                    _ => dressed::Third::open(&own, &four, self.color).map(|s| Box::new(s) as _),
                };
                let source = source.map_err(|e| log::warn!("no pictures of Settlers IV for {}: {e}", tribe.game.title())).ok();
                self.dressed.push((tribe.game, source));
                self.dressed.len() - 1
            }
        };
        let source = self.dressed[at].1.as_deref_mut()?;
        let who = Who { tribe, home: tribe.number };
        match thing {
            Thing::Tribe => None,
            Thing::Building(name) => source.building(who, name),
            Thing::Unit(name) => source.unit(who, name),
            Thing::Good(name) => source.good(who, name),
        }
    }

    /// Files are open.
    pub fn is_open(&self) -> bool {
        !self.open.is_empty() || !self.dressed.is_empty()
    }

    /// Closes all files.
    pub fn close(&mut self) {
        self.open.clear();
        self.dressed.clear();
    }

    fn source(&mut self, game: GameId, folder: PathBuf) -> Option<&mut (dyn Source + 'static)> {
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
        self.open[at].2.as_deref_mut()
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

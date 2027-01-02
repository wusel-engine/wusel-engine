// SPDX-License-Identifier: GPL-3.0-or-later

//! Buildings, goods and professions as the windows know them: those of The Settlers II, or numbers
//! for which the match has names ([`crate::look::Others`]) and pictures ([`crate::gpu::Pictures`]).

use std::fmt;
use wusel_formats_s2::content;

macro_rules! kinds {
    ($(#[$more:meta])* $name:ident { $($one:ident)* }) => {
        $(#[$more])*
        #[derive(Clone, Copy, PartialEq, Eq, Hash)]
        pub enum $name {
            /// The Settlers II has it, or one of its addons.
            Own(content::$name),
            /// Only the match knows what it is.
            Other(u16),
        }

        // (so that they are written like those of the game)
        #[allow(non_upper_case_globals)]
        impl $name {
            $(pub const $one: Self = Self::Own(content::$name::$one);)*
        }

        impl $name {
            pub const ALL: [Self; content::$name::ALL.len()] = {
                let mut all = [Self::Other(0); content::$name::ALL.len()];
                let mut i = 0;
                while i < all.len() {
                    all[i] = Self::Own(content::$name::ALL[i]);
                    i += 1;
                }
                all
            };
            /// What the addons bring.
            pub const EXTRA: [Self; content::$name::EXTRA.len()] = {
                let mut all = [Self::Other(0); content::$name::EXTRA.len()];
                let mut i = 0;
                while i < all.len() {
                    all[i] = Self::Own(content::$name::EXTRA[i]);
                    i += 1;
                }
                all
            };

            pub fn every() -> impl Iterator<Item = Self> {
                content::$name::every().map(Self::Own)
            }

            pub fn own(self) -> Option<content::$name> {
                match self {
                    Self::Own(own) => Some(own),
                    Self::Other(_) => None,
                }
            }

            /// Its own number among those of its kind.
            pub fn number(self) -> u32 {
                match self {
                    Self::Own(own) => own as u32,
                    Self::Other(n) => 1000 + u32::from(n),
                }
            }

            pub fn other(self) -> Option<u16> {
                match self {
                    Self::Own(_) => None,
                    Self::Other(n) => Some(n),
                }
            }
        }

        impl From<content::$name> for $name {
            fn from(own: content::$name) -> Self {
                Self::Own(own)
            }
        }

        impl fmt::Debug for $name {
            fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
                match self {
                    Self::Own(own) => fmt::Debug::fmt(own, f),
                    Self::Other(n) => write!(f, "{}{n}", stringify!($name)),
                }
            }
        }
    };
}

kinds! {
    /// Letters in savegames name the buildings of The Settlers II as they always did.
    #[derive(serde::Serialize, serde::Deserialize)]
    #[serde(untagged)]
    Building {
        Headquarters Barracks Guardhouse Watchtower Fortress GraniteMine CoalMine IronMine GoldMine LookoutTower
        Catapult Woodcutter Fishery Quarry Forester Slaughterhouse Hunter Brewery Armory Metalworks IronSmelter
        PigFarm Storehouse Mill Bakery Sawmill Mint Well Shipyard Farm DonkeyBreeding Harbor Skinner Vineyard Winery
        Temple Tannery LeatherWorks Charburner
    }
}

kinds! {
    Good {
        Beer Tongs Hammer Axe Saw PickAxe Shovel Crucible RodAndLine Scythe WaterEmpty Water Cleaver RollingPin Bow
        Boat Sword Iron Flour Fish Bread ShieldRomans Wood Boards Stones ShieldVikings ShieldAfricans Grain Coins
        Gold IronOre Coal Meat Ham ShieldJapanese Grapes Wine Skins Leather Armor
    }
}

kinds! {
    Job {
        Helper Woodcutter Fisher Forester Carpenter Stonemason Hunter Farmer Miller Baker Butcher Miner Brewer
        PigBreeder DonkeyBreeder IronFounder Minter Metalworker Armorer Builder Planer Private PrivateFirstClass
        Sergeant Officer General Geologist Shipwright Scout CharBurner Winegrower Vintner TempleServant Skinner
        Tanner LeatherWorker
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn written_like_those_of_the_game() {
        for b in Building::every() {
            assert_eq!(format!("{b:?}"), format!("{:?}", b.own().unwrap()));
        }
        assert_eq!(format!("{:?}", Building::Other(3)), "Building3");
        assert!(matches!(Good::from(content::Good::Wood), Good::Wood));
        assert!(Job::ALL.into_iter().chain(Job::EXTRA).eq(Job::every()));
        assert_eq!(Good::Other(7).other(), Some(7));
    }
}

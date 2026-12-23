// SPDX-License-Identifier: GPL-3.0-or-later

//! What the addons of Return to the Roots add to The Settlers II (wine, leather, charburners)
//! has no pictures in the player's files. This is the one table that says what it looks like:
//! [`building`], [`good`], [`job`]. Some pictures come with the engine ([`archive`], see
//! `extra/README.md` for whose they are); everything else is a stand-in put together from the
//! original's: a similar building with a good lying before it.
//!
//! To replace a stand-in, add the pictures to the archive and change its line here.

use crate::Archive;
use crate::content::{Building, Good, Job, Nation, Sprite};
use std::sync::OnceLock;

/// The pictures that come with the engine, for [`crate::content::PALETTE`].
pub fn archive() -> &'static Archive {
    static ARCHIVE: OnceLock<Archive> = OnceLock::new();
    ARCHIVE.get_or_init(|| {
        Archive::parse_lst(include_bytes!("../extra/rttr.lst")).unwrap_or_default()
    })
}

/// What a building of the addons looks like.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum House {
    /// Entries of [`archive`].
    Own(Own),
    /// Like this building of the original, with some of this good before it.
    Like(Building, Good),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Own {
    /// The house, its shadow, the scaffold, its shadow and the open door; then the same five in
    /// winter.
    first: usize,
    pub icon: usize,
    /// Whose scaffold stands in when there is none.
    pub scaffold: Option<Building>,
}

impl Own {
    fn at(self, winter: bool) -> usize {
        self.first + if winter { 5 } else { 0 }
    }

    pub fn sprite(self, winter: bool) -> Sprite {
        Sprite { picture: self.at(winter), shadow: Some(self.at(winter) + 1) }
    }

    pub fn skeleton(self, winter: bool) -> Sprite {
        Sprite { picture: self.at(winter) + 2, shadow: Some(self.at(winter) + 3) }
    }

    pub fn door(self, winter: bool) -> usize {
        self.at(winter) + 4
    }
}

/// `None` for the original's own buildings.
pub fn building(kind: Building, nation: Nation) -> Option<House> {
    use Building as B;
    let own = |first, icon, scaffold| House::Own(Own { first, icon, scaffold });
    Some(match (kind, nation) {
        (B::Temple, Nation::Romans) => own(0, 40, None),
        (B::Temple, Nation::Vikings) => own(10, 41, None),
        (B::Temple, Nation::Japanese) => own(20, 42, Some(B::Storehouse)),
        (B::Temple, Nation::Africans) => House::Like(B::Storehouse, Good::Gold),
        (B::Skinner, Nation::Romans) => own(30, 43, None),
        (B::Skinner, _) => House::Like(B::Hunter, Good::Skins),
        (B::Vineyard, _) => House::Like(B::Farm, Good::Grapes),
        (B::Winery, _) => House::Like(B::Brewery, Good::Wine),
        (B::Tannery, _) => House::Like(B::Slaughterhouse, Good::Leather),
        (B::LeatherWorks, _) => House::Like(B::Armory, Good::Armor),
        (B::Charburner, _) => House::Like(B::Woodcutter, Good::Coal),
        _ => return None,
    })
}

/// Which building of the original has the same pictures, for places, signs and smoke.
pub fn like(kind: Building, nation: Nation) -> Building {
    match building(kind, nation) {
        Some(House::Like(like, _)) => like,
        _ => kind,
    }
}

/// Where a good is shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    Icon,
    Flag,
    /// Small: on a donkey, a boat or a carrier.
    Donkey,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Thing {
    /// Entry of [`archive`].
    Own(usize),
    /// The picture of this good, multiplied with a colour.
    Like(Good, [u8; 3]),
}

/// `None` for the original's own goods.
pub fn good(good: Good, place: Place) -> Option<Thing> {
    let n = Good::EXTRA.iter().position(|&g| g == good)?;
    let picture = 50 + n + 5 * place as usize;
    Some(match (good, place) {
        // There is only the glass for windows: a red barrel.
        (Good::Wine, Place::Flag | Place::Donkey) => Thing::Like(Good::Beer, [255, 130, 130]),
        _ => Thing::Own(picture),
    })
}

/// Armour that is not to be delivered, in [`archive`].
pub const NO_ARMOR: usize = 65;

/// Who somebody of the addons looks like, and the good that tells them apart in windows.
/// `None` for the original's own people.
pub fn job(job: Job) -> Option<(Job, Good)> {
    Some(match job {
        Job::CharBurner => (Job::Woodcutter, Good::Coal),
        Job::Winegrower => (Job::Farmer, Good::Grapes),
        Job::Vintner => (Job::Brewer, Good::Wine),
        Job::TempleServant => (Job::Minter, Good::Gold),
        Job::Skinner => (Job::Hunter, Good::Skins),
        Job::Tanner => (Job::Butcher, Good::Leather),
        Job::LeatherWorker => (Job::Armorer, Good::Armor),
        _ => return None,
    })
}

/// Vines in [`archive`]: `kind` 0-1, `size` 0-3 (ripe), 4 when they are cut.
pub fn vine(kind: u8, size: u8) -> Sprite {
    let n = 70 + kind.min(1) as usize * 5 + size.min(4) as usize;
    Sprite { picture: n, shadow: Some(n + 10) }
}

/// The charburner's pile in [`archive`].
pub mod pile {
    /// The ground on which it is built.
    pub const GROUND: usize = 90;
    pub const WOOD: usize = 91;
    /// Smouldering: two pictures.
    pub const GLOWING: usize = 92;
    pub const COVERED: usize = 93;
    /// The cover comes off, six steps from [`COVERED`] on.
    pub const UNCOVERED: usize = 93;
    /// The coal is taken away, six steps.
    pub const HARVEST: usize = 99;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_picture_is_there() {
        let there = |n: usize| assert!(archive().picture(n).is_some(), "{n}");
        for kind in Building::EXTRA {
            for nation in Nation::ALL {
                match building(kind, nation) {
                    Some(House::Own(own)) => {
                        there(own.icon);
                        for winter in [false, true] {
                            there(own.sprite(winter).picture);
                            there(own.door(winter));
                            if own.scaffold.is_none() {
                                there(own.skeleton(winter).picture);
                            }
                        }
                    }
                    Some(House::Like(like, _)) => assert!(Building::ALL.contains(&like)),
                    None => panic!("{kind:?}"),
                }
            }
        }
        for g in Good::EXTRA {
            for place in [Place::Icon, Place::Flag, Place::Donkey] {
                match good(g, place) {
                    Some(Thing::Own(n)) => there(n),
                    Some(Thing::Like(like, _)) => assert!(Good::ALL.contains(&like)),
                    None => panic!("{g:?}"),
                }
            }
        }
        for j in Job::EXTRA {
            assert!(job(j).is_some_and(|(like, _)| Job::ALL.contains(&like)), "{j:?}");
        }
        there(NO_ARMOR);
        (0..2).for_each(|kind| (0..5).for_each(|size| there(vine(kind, size).picture)));
        (pile::GROUND..pile::HARVEST + 6).for_each(there);
        assert!(Building::ALL.iter().all(|&b| building(b, Nation::Romans).is_none()));
        assert!(Good::ALL.iter().all(|&g| good(g, Place::Icon).is_none()));
        assert!(Job::ALL.iter().all(|&j| job(j).is_none()));
    }
}

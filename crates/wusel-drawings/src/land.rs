// SPDX-License-Identifier: GPL-3.0-or-later

//! Our own pictures of what grows and lies on the land of Widelands and is not in The Settlers II,
//! in the manner of the latter: fields of blackroot and cassava, berry bushes, cocoa trees, the
//! ponds that a clay digger leaves and dikes.
//!
//! `art/buildings/land2.py` paints them, `pack.py` there puts them into `pictures/land` and writes
//! `land_table.rs`.
//!
//! ```
//! use wusel_drawings::land::{Thing, find, of_widelands};
//!
//! assert_eq!(of_widelands("berry_bush_currant_red_ripe"), Some((Thing::Redcurrants, 3)));
//! let (field, shadow) = find(Thing::Blackroot, 3);
//! assert!(field.get().width > 60 && shadow.shadow);
//! ```

use crate::Picture;
use crate::land_table::LAND;
use crate::sheet::Frame;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Thing {
    /// A field; the last stage is what the harvest leaves.
    Blackroot,
    /// The same.
    Cassava,
    /// A tree: sapling, pole, mature and old with pods.
    Cocoa,
    /// Dry, with young fish, with grown fish.
    Pond,
    /// Has one picture.
    Dike,
    /// This and those that follow are bushes in four sizes; the last one bears.
    Blueberries,
    Blackcurrants,
    Redcurrants,
    Hackberries,
    Juniper,
    Raspberries,
    SeaBuckthorn,
    StinkTree,
    Strawberries,
}

impl Thing {
    pub const ALL: [Self; 14] = [
        Self::Blackroot,
        Self::Cassava,
        Self::Cocoa,
        Self::Pond,
        Self::Dike,
        Self::Blueberries,
        Self::Blackcurrants,
        Self::Redcurrants,
        Self::Hackberries,
        Self::Juniper,
        Self::Raspberries,
        Self::SeaBuckthorn,
        Self::StinkTree,
        Self::Strawberries,
    ];

    /// How many pictures it has while it grows, with the last one.
    pub fn stages(self) -> u8 {
        (LAND[self as usize].len() / 2) as u8
    }
}

/// Picture and shadow; their point is the point of the map. Larger stages count as the last one.
pub fn find(thing: Thing, stage: u8) -> (&'static Picture, &'static Picture) {
    let at = usize::from(stage.min(thing.stages() - 1)) * 2;
    let pictures = LAND[thing as usize];
    (&pictures[at], &pictures[at + 1])
}

/// The same in the manner of The Settlers IV: `art/buildings/glb4.py`.
pub fn in_four(thing: Thing, stage: u8) -> Frame {
    crate::four_table::LAND.frame(thing as usize, usize::from(stage.min(thing.stages() - 1)))
}

/// What an immovable of Widelands with this name is, and its stage.
pub fn of_widelands(name: &str) -> Option<(Thing, u8)> {
    if name == "dike" {
        return Some((Thing::Dike, 0));
    }
    let (what, age) = name.rsplit_once('_')?;
    let among = |ages: &[&str]| ages.iter().position(|a| *a == age).map(|n| n as u8);
    let field = || among(&["tiny", "small", "medium", "ripe", "harvested"]);
    let (thing, stage) = match what {
        "blackrootfield" => (Thing::Blackroot, field()),
        "cassavafield" => (Thing::Cassava, field()),
        "cocoa_tree" => (Thing::Cocoa, among(&["sapling", "pole", "mature", "old"])),
        "pond" => (Thing::Pond, among(&["dry", "growing", "mature"])),
        _ => {
            let bush = match what.strip_prefix("berry_bush_")? {
                "blueberry" => Thing::Blueberries,
                "currant_black" => Thing::Blackcurrants,
                "currant_red" => Thing::Redcurrants,
                "desert_hackberry" => Thing::Hackberries,
                "juniper" => Thing::Juniper,
                "raspberry" => Thing::Raspberries,
                "sea_buckthorn" => Thing::SeaBuckthorn,
                "stink_tree" => Thing::StinkTree,
                "strawberry" => Thing::Strawberries,
                _ => return None,
            };
            (bush, among(&["tiny", "small", "medium", "ripe"]))
        }
    };
    Some((thing, stage?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pictures_are_whole_and_stand_on_their_point() {
        for (n, thing) in Thing::ALL.into_iter().enumerate() {
            assert_eq!(thing as usize, n);
            for stage in 0..thing.stages() {
                let what = format!("{thing:?} {stage}");
                let (plant, shadow) = find(thing, stage);
                assert!(!plant.shadow && shadow.shadow, "{what}");
                let i = plant.get();
                assert!((8..80).contains(&i.width) && (8..50).contains(&i.height), "{what}: {} x {}", i.width, i.height);
                assert!((0..i.width as i32).contains(&plant.origin[0]), "{what}");
                assert!((0..=i.height as i32).contains(&plant.origin[1]), "{what}");
                assert!(i.rgba.chunks(4).all(|c| c[3] == 0 || c[3] == 255), "{what}");
                assert!(shadow.get().rgba.chunks(4).all(|c| c[3] == 0 || c[3] == 64), "{what}");
            }
        }
        assert_eq!(find(Thing::Pond, 9).0.origin, find(Thing::Pond, 2).0.origin);
    }

    #[test]
    fn all_are_there_for_the_settlers_iv() {
        for thing in Thing::ALL {
            for stage in 0..thing.stages() {
                let body = in_four(thing, stage).body.pixels;
                assert!((12..160).contains(&body.width) && (8..120).contains(&body.height), "{thing:?} {stage}: {} x {}", body.width, body.height);
            }
        }
    }

    #[test]
    fn bushes_and_trees_grow() {
        for thing in Thing::ALL.into_iter().filter(|t| t.stages() == 4) {
            let covered = |stage| find(thing, stage).0.get().rgba.chunks(4).filter(|c| c[3] > 0).count();
            assert!((1..4).all(|s| covered(s) > covered(s - 1)), "{thing:?}");
        }
    }

    #[test]
    fn names_of_widelands() {
        for (name, found) in [
            ("blackrootfield_tiny", Some((Thing::Blackroot, 0))),
            ("cassavafield_harvested", Some((Thing::Cassava, 4))),
            ("cocoa_tree_old", Some((Thing::Cocoa, 3))),
            ("pond_growing", Some((Thing::Pond, 1))),
            ("dike", Some((Thing::Dike, 0))),
            ("berry_bush_desert_hackberry_small", Some((Thing::Hackberries, 1))),
            ("pond_coal", None),
            ("wheatfield_ripe", None),
            ("berry_bush_blueberry_old", None),
            ("ashes", None),
        ] {
            assert_eq!(of_widelands(name), found, "{name}");
        }
    }
}

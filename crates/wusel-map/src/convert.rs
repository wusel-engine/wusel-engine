// SPDX-License-Identifier: GPL-3.0-or-later

//! A map of Settlers III as one of Settlers IV, for matches with tribes of both. Both games have
//! the same grid and the same numbers of terrains, so every point keeps its place.
//!
//! Only the land comes along, with trees, stones and what is there to be looked at. Buildings,
//! people and goods of the map stay behind: in such a match everybody begins with a tower.

use crate::doc::{Document, Game, Layer, Mode, Player, Resource};
use crate::names::{ObjectKind, object_kind};
use crate::terrain::{self, GRASS};
use crate::{Error, Result, light, tidy};

/// A step of Settlers III is as high as 80/33 steps of Settlers IV.
fn height(there: u16) -> u16 {
    ((u32::from(there) * 80 + 16) / 33).min(255) as u16
}

/// What stands in Settlers IV for a thing of Settlers III.
fn object(name: &str) -> Option<String> {
    let (kind, number) = match name.rsplit_once('_') {
        Some((kind, n)) => (kind, n.parse::<u16>().unwrap_or(1)),
        None => (name, 1),
    };
    // one of so many
    let one = |name: &str, first: u16, count: u16| Some(format!("s4:{name}{}", first + (number - 1) % count));
    match kind {
        "s3:tree" => {
            let there = match number {
                6..=9 => 5,        // conifers
                11 | 12 => 6,      // palms
                n => 1 + n / 2 % 4, // broadleaf trees
            };
            Some(format!("s4:tree{there:02}{}", if number % 2 == 0 { 'a' } else { 'b' }))
        }
        // 1 is whole and has 12 pieces, 13 is used up; in Settlers IV 00 has one piece
        "s3:cuttable_stone" => (number < 13).then(|| format!("s4:stonemine1_{:02}", 12 - number)),
        "s3:big_stone" if number == 1 => Some("s4:stonegreyish1".into()),
        "s3:big_stone" => one("stonegreyish", 2, 8),
        "s3:stone" => one("stonebrownish", 1, 4),
        "s3:small_stone" => Some("s4:stonebrownish9".into()),
        "s3:wreck" => Some("s4:wreck1".into()),
        "s3:grave" => Some("s4:grave1".into()),
        "s3:small_plant" => one("grass", 1, 10),
        "s3:mushroom" => one("mushroom", 1, 3),
        "s3:tree_stump" | "s3:dead_tree" => one("branch", 1, 4),
        "s3:cactus" => one("cactus", 1, 4),
        "s3:bones" => Some("s4:skeletondesert1".into()),
        "s3:flower" => one("flower", 1, 5),
        "s3:small_shrub" => one("bush", 1, 4),
        "s3:shrub" => one("bush", 5, 5),
        "s3:reed" => one("reed", 1, 3),
        "s3:reef" => one("reeve", 1, 4),
        _ => None,
    }
}

pub fn s3_to_s4(from: &Document) -> Result<Document> {
    if from.ground() != Game::S3 {
        return Err(Error::Invalid("this is no map of Settlers III".into()));
    }
    let mut to = Document::blank(Game::S4, 0, from.w, from.h);
    let known = terrain::kinds(&to);
    let ground = |v: u16| if known.get(usize::from(v)).copied().flatten().is_some() { v } else { GRASS };
    to.set_layer(Layer::Ground, from.full_layer(Layer::Ground).iter().map(|&v| ground(v)).collect());
    to.set_layer(Layer::Height, from.full_layer(Layer::Height).iter().map(|&v| height(v)).collect());
    let below = |v: u16| match Resource::read(v) {
        // There are no gems in Settlers IV. Its granite is a use for the place, and stands for
        // gems in Settlers III.
        Some((Resource::Gems, amount)) => Resource::Stone.value(amount.min(15)),
        Some((kind, amount)) => kind.value(amount.min(15)),
        None => 0,
    };
    to.set_layer(Layer::Resource, from.full_layer(Layer::Resource).iter().map(|&v| below(v)).collect());

    let mut numbers = vec![0];
    for (_, name) in from.names().iter() {
        numbers.push(match object(name) {
            Some(there) => to.names.add(&there)?,
            None => 0,
        });
    }
    to.set_layer(Layer::Object, from.full_layer(Layer::Object).iter().map(|&v| numbers.get(usize::from(v)).copied().unwrap_or(0)).collect());
    let objects = tidy::object_kinds(&to);
    let unfit: Vec<usize> = (0..to.cells())
        .filter(|&i| to.get(Layer::Object, i) != 0 && !tidy::object_fits(&to, &known, &objects, i))
        // (the maps' trees and stones do stand where they stand)
        .filter(|&i| !matches!(object_kind(to.object(i)), ObjectKind::Tree | ObjectKind::Stone))
        .collect();
    for i in unfit {
        to.put(Layer::Object, i, 0);
    }

    let grid = to.grid();
    let feet = tidy::footprints(&to);
    let reach = tidy::reach(&feet);
    let blocked = (0..to.cells()).map(|i| tidy::blocked_bits(&to, &grid, i, &known, &feet, reach)).collect();
    to.set_layer(Layer::Blocked, blocked);
    let bright = (0..to.cells()).map(|i| light::value(&to, &grid, i).unwrap_or(8)).collect();
    to.set_layer(Layer::Light, bright);

    to.info = crate::doc::Info { mode: Mode::Conflict, script: None, ..from.info.clone() };
    // (tribes of Settlers III mean nothing in Settlers IV)
    to.info.players = from.info.players.iter().map(|p| Player { tribe: String::new(), ..p.clone() }).collect();
    to.validate()?;
    Ok(to)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::edit::Editor;

    #[test]
    fn the_land_keeps_its_places() {
        let mut from = Editor::new(Document::new(Game::S3, 0, 128, 128).unwrap());
        let at = |x: usize, y: usize| x + y * 128;
        let tree = from.name("s3:tree_1").unwrap();
        let stone = from.name("s3:cuttable_stone_1").unwrap();
        for y in 20..100 {
            for x in 20..100 {
                from.set(Layer::Ground, at(x, y), GRASS);
                from.set(Layer::Height, at(x, y), 10);
            }
        }
        from.set(Layer::Object, at(40, 40), tree);
        from.set(Layer::Object, at(50, 40), stone);
        from.set(Layer::Ground, at(60, 60), terrain::MOUNTAIN);
        from.set(Layer::Resource, at(60, 60), Resource::Gems.value(9));
        let to = s3_to_s4(from.doc()).unwrap();
        assert_eq!((to.ground(), to.size()), (Game::S4, (128, 128)));
        assert_eq!(to.object(at(40, 40)), "s4:tree01b");
        assert_eq!(to.object(at(50, 40)), "s4:stonemine1_11");
        assert_eq!(to.get(Layer::Height, at(30, 30)), 24);
        assert_eq!(to.resource(at(60, 60)), Some((Resource::Stone, 9)));
        let blocked = |x, y| to.get(Layer::Blocked, at(x, y)) & crate::doc::blocked::WALK != 0;
        assert!(blocked(40, 40) && blocked(50, 40) && blocked(5, 5) && !blocked(45, 45));
        // and it can be written as a file of Settlers IV
        let file = crate::formats::for_playing(&to).unwrap();
        assert_eq!(crate::formats::Format::of(&file), Some(crate::formats::Format::S4));
        assert!(s3_to_s4(&to).is_err());
    }
}

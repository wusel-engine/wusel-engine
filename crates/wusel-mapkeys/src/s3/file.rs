// SPDX-License-Identifier: GPL-3.0-or-later

//! Names that stand for a map, and the map as a file of Settlers III.

use super::{Key, Map, generate};
use crate::kept::Kept;
use std::path::Path;
use wusel_formats_s3::map::{Area, MapFile, MapInfo, MapVersion, Player, PlayerKind, StartGoods, TeamPlace, TeamSetup, Tile, part, types, write};
use wusel_formats_s3::{Error, Result};

/// Ending of the names.
pub const ENDING: &str = "s3world";

/// Makes the map that a name stands for; `None` if it is the name of a file.
pub fn open(path: &Path) -> Option<Result<MapFile>> {
    static MADE: Kept<Key> = Kept::new();
    let is_one = path.extension().is_some_and(|e| e.eq_ignore_ascii_case(ENDING));
    is_one.then(|| {
        let key = crate::name::key_in::<Key>(path).ok_or_else(|| Error::Invalid(format!("{}: {}", path.display(), crate::NoKey)))?;
        MapFile::parse(MADE.get(&key, || generate(&key).file()).to_vec())
    })
}

impl Map {
    /// The map as a file of Settlers III.
    pub fn file(&self) -> Vec<u8> {
        let blocked = self.blocked();
        let tile = |i: usize| Tile {
            height: self.height[i],
            landscape: self.ground[i],
            object: self.object[i],
            owner: None,
            accessible: blocked[i].into(),
            resource: self.resource[i] >> 4,
            resource_amount: self.resource[i] & 15,
        };
        let size = u32::from(self.key.size);
        let area = Area { size, height: size, tiles: (0..self.ground.len()).map(tile).collect() };
        let info = MapInfo { single_player: false, player_count: self.key.players.into(), start_goods: StartGoods::Medium };
        let player = |(x, y): (i32, i32)| Player { people: None, guest: None, start_x: x as u32, start_y: y as u32, name: String::new() };
        let players: Vec<Player> = self.starts().map(player).collect();
        let places = (0..self.key.players).map(|team| TeamPlace { team, player: PlayerKind::Anybody }).collect();
        write::file(
            MapVersion::Amazons,
            &[
                (part::MAP_INFO, 0, write::info(&info)),
                (part::PLAYERS, 0, write::players(&players)),
                (part::TEAMS, 0, write::team_setup(&TeamSetup { name: String::new(), places })),
                (part::AREA, 0, write::area(&area)),
                (part::SETTLERS, 0, write::settlers(&[])),
                (part::BUILDINGS, 0, write::buildings(&[])),
                (part::STACKS, 0, write::stacks(&[])),
            ],
        )
    }

    /// Where nobody can walk: water, swamp, snow, trees and stones.
    fn blocked(&self) -> Vec<bool> {
        let mut out: Vec<bool> = self.ground.iter().map(|g| matches!(g, 0..=7 | 80 | 81 | 128 | 129)).collect();
        for (i, object) in self.object.iter().enumerate().filter(|o| *o.1 > 0) {
            let around = match types::map_object(*object) {
                Some(types::MapObject::CuttableStone(_)) => 1,
                Some(types::MapObject::Tree(_)) => 0,
                _ => match object {
                    // big stones, old stones with signs, a grave
                    1 | 13..=20 | 34 => 1,
                    // dead trees, cactuses
                    43..=47 => 0,
                    _ => continue,
                },
            };
            self.grid.near(i, around).for_each(|j| out[j] = true);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::key::Mirror;

    #[test]
    fn a_file_that_can_be_read() {
        let key = Key { seed: 11, players: 6, mirror: Mirror::Short, ..Key::default() };
        let map = generate(&key);
        let file = MapFile::parse(map.file()).unwrap();
        assert!(file.checksum_ok);
        assert_eq!((file.info().unwrap().player_count, file.size().unwrap()), (6, 384));
        let starts: Vec<(i32, i32)> = file.players().unwrap().iter().map(|p| (p.start_x as i32, p.start_y as i32)).collect();
        assert_eq!(starts, map.starts().collect::<Vec<_>>());
        assert_eq!(file.team_setups().unwrap()[0].places.len(), 6);
        assert!(file.buildings().unwrap().is_empty() && file.settlers().unwrap().is_empty() && file.stacks().unwrap().is_empty());
        let area = file.area().unwrap();
        for (i, t) in area.tiles.iter().enumerate() {
            assert_eq!((t.height, t.landscape, t.object, t.resource << 4 | t.resource_amount), (map.height[i], map.ground[i], map.object[i], map.resource[i]));
            assert!(t.landscape_type().is_some() && t.owner.is_none(), "ground {}", t.landscape);
            assert!(t.object == 0 || types::map_object(t.object).is_some(), "object {}", t.object);
        }
    }

    #[test]
    fn opened_by_its_name() {
        assert!(open("RD_LSGN5SF0.s4world".as_ref()).is_none() && open("island.map".as_ref()).is_none());
        assert!(open("RD_LSGN5SF0.s3world".as_ref()).is_some_and(|m| m.is_err()));
        let key = Key { seed: 12, ..Key::default() };
        let map = open(format!("/maps/rd_{key}.S3World").as_ref()).unwrap().unwrap();
        assert_eq!(map.bytes(), generate(&key).file());
    }
}

// SPDX-License-Identifier: GPL-3.0-or-later

//! Settlers I has no files with maps: a number of 16 digits and a size make a world. The
//! list of maps shows some that are good to play on, as names of files that do not exist
//! (`wusel_formats_s1::map::World::path`). Worlds that somebody has drawn are files of the map
//! editor.

use crate::ground::{Cell, Grid, Ground, Start, Surface};
use crate::maps::{Land, MapEntry, What, random_maps};
use crate::{Head, Text};
use std::path::{Path, PathBuf};
use wusel_formats_s1::map::{Size, World};
use wusel_match::GameId;
use wusel_match::setup::{FirstWorld, s1_parties};

/// For each size from 1 to 8: every castle has room, wood, stones, water and all kinds of ore
/// near it. Found with `cargo run --release -p wusel-match --example worlds`.
const GOOD: [&[&str]; 8] = [
    &["7258286264246656", "1425435264418712", "8213313858232478"],
    &["2486772852241132", "5338231586117474", "7446686482235832", "4263254354534882"],
    &["7625144467881864", "7261716186537211", "5422312634813616", "7781453714573473", "8522663483655878"],
    &["8663323187112554", "2748668665544825", "4386473677762517", "7223227838482311", "2773143335841527"],
    &["8435358158738544", "5627671617217563", "2853673746152284", "6114726488155254", "7523314516235545"],
    &["8221524247348564", "8731132254342758", "7863745756827427", "5625335871351773", "8212628511752873"],
    &["8738125876365243", "8148222685222672", "5758618725838836", "6446631678413228"],
    &["8223864116535481", "3546411533811141", "6185773737565535", "3344734282887884"],
];

/// The file name that stands for a world; `None` if the number is none.
pub fn path(number: &str, size: u8) -> Option<PathBuf> {
    Some(World { number: number.parse().ok()?, size: Size::new(size).ok()? }.path())
}

/// The same for several of them side by side and below each other.
pub fn repeated(number: &str, size: u8, across: u16, down: u16) -> Option<PathBuf> {
    let size = Size::new(size).ok()?.repeated(across, down)?;
    Some(World { number: number.parse().ok()?, size }.path())
}

/// `7258 2862 6424 6656`
pub fn title(world: &World) -> String {
    let digits = world.number.to_string();
    let four: Vec<&str> = (0..4).map(|i| &digits[4 * i..4 * i + 4]).collect();
    four.join(" ")
}

pub(crate) fn list() -> Vec<MapEntry> {
    let of = |(numbers, size): (&&[&str], u8)| numbers.iter().filter_map(move |n| path(n, size)).collect::<Vec<_>>();
    let entry = |path: PathBuf| {
        let h = head(&path).ok()?;
        Some(MapEntry {
            name: Text::Game(h.name?),
            width: h.width,
            height: h.height,
            players: h.players,
            land: h.land,
            what: What::File(path),
            ..random_maps(GameId::S1)
        })
    };
    GOOD.iter().zip(1..).flat_map(of).filter_map(entry).collect()
}

fn world(path: &Path) -> Result<World, String> {
    World::from_path(path).ok_or_else(|| format!("{}: no number of a world", path.display()))
}

pub(crate) fn head(path: &Path) -> Result<Head, String> {
    let world = world(path)?;
    Ok(Head {
        name: Some(title(&world)),
        width: world.size.columns() as u32,
        height: world.size.rows() as u32,
        players: s1_parties(&world),
        // (all of them have a little of everything)
        land: Some(Land::Green),
        ..Head::default()
    })
}

/// Of a world that somebody has drawn.
pub(crate) fn drawn_head(path: &Path) -> Result<Head, String> {
    let h = wusel_map::file::peek_file(path).map_err(|e| e.to_string())?;
    let filled = |s: String| Some(s.trim().to_string()).filter(|s| !s.is_empty());
    Ok(Head {
        name: filled(h.title),
        author: filled(h.author),
        width: h.width.into(),
        height: h.height.into(),
        players: h.players,
        single_player: h.players == 1,
        ..Head::default()
    })
}

pub(crate) fn ground(path: &Path, _details: bool) -> Result<Ground, String> {
    ground_of(&FirstWorld::open(path)?)
}

pub(crate) fn ground_of(world: &FirstWorld) -> Result<Ground, String> {
    let map = world.map()?;
    let size = map.size;
    if size.cells() * 2 > crate::ground::MAX_CELLS {
        return Err("impossible size".into());
    }
    let surface = |kind: u8| match kind {
        0..=3 => Surface::Water,
        8..=10 => Surface::Desert,
        11..=13 => Surface::Mountain,
        14.. => Surface::Snow,
        _ => Surface::Grass,
    };
    let mut cells = Vec::with_capacity(size.cells() * 2);
    for row in 0..size.rows() as i32 {
        for x in 0..size.columns() as i32 {
            // the rows of the file lean, those of the picture go to and fro
            let c = map.cell(x + (row + 1) / 2, row);
            let tree = matches!(c.object, 8..=23);
            cells.extend([c.up, c.down].map(|kind| Cell { surface: surface(kind), height: c.height, tree }));
        }
    }
    let place = |(i, p): (usize, Option<(u16, u16)>)| p.map(|(x, y)| Start { player: i as u8, x: f32::from(x) * 2.0 + 0.5, y: y.into() });
    let starts = world.castles().into_iter().enumerate().filter_map(place).collect();
    Ok(Ground { width: size.columns() * 2, cells, grid: Grid::Triangles, starts, shelf: 2, relief: 0.14 })
}

#[cfg(test)]
mod tests {
    use super::*;
    use wusel_map::doc::{Document, Game, Player};
    use wusel_map::edit::Editor;

    /// In the list are only those that can be played: files of the editor for other games are
    /// work that somebody has begun.
    #[test]
    fn worlds_of_the_editor() {
        let folder = std::env::temp_dir().join(format!("wusel-worlds-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        for game in [Game::S1, Game::S2] {
            let mut e = Editor::new(Document::new(game, 0, 64, 96).unwrap());
            e.edit_info("test", |i| {
                i.title = " Hills ".into();
                i.players = vec![Player { start: Some((10, 21)), ..Player::default() }, Player::default()];
            });
            let path = folder.join(format!("{game:?}.wuselmap"));
            wusel_map::file::save(e.doc(), &path).unwrap();
            let format = crate::format_of(&path, &crate::FORMATS);
            assert_eq!(format.map(|f| f.game), (game == Game::S1).then_some(GameId::S1));
            let Some(f) = format else { continue };
            let h = (f.head)(&path).unwrap();
            assert_eq!((h.name.as_deref(), h.width, h.height, h.players), (Some("Hills"), 64, 96, 2));
            let g = (f.ground)(&path, true).unwrap();
            assert_eq!((g.width, g.cells.len(), g.starts.len()), (128, 64 * 96 * 2, 1));
            // eleven to the left of where the leaning rows have it: 63 as there are 64
            assert_eq!((g.starts[0].x, g.starts[0].y), (63.0 * 2.0 + 0.5, 21.0));
            assert_eq!(g.land(), Land::Green);
        }
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn worlds_in_the_list_can_be_drawn() {
        let all = list();
        assert!(all.len() > 30);
        for m in &all {
            let path = m.path().unwrap();
            assert!(crate::format_of(path, &crate::FORMATS).is_some_and(|f| f.game == GameId::S1));
            assert!(m.width >= 32 && m.players >= 2, "{path:?}");
        }
        let p = crate::preview(all[8].path().unwrap(), 200, 200).unwrap();
        assert!(p.rgba.iter().any(|&b| b != 0));
        assert_eq!(all[0].name, Text::Game("7258 2862 6424 6656".into()));
    }
}

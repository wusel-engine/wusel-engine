//! Where people can begin on the installed maps, and how long it takes to find out:
//! `starts [game] [part of a map's name]`. Slow or strange maps only, unless a name is given.

use std::path::PathBuf;
use std::time::Instant;
use wusel_match::setup::{MapData, Setup};
use wusel_match::starts::Spots;
use wusel_match::{GameId, Rulebook, files};

fn maps(folder: PathBuf, ending: &str) -> Vec<PathBuf> {
    let (mut maps, mut folders) = (Vec::new(), vec![folder]);
    while let Some(f) = folders.pop() {
        for p in std::fs::read_dir(&f).into_iter().flatten().flatten().map(|e| e.path()) {
            if p.extension().is_some_and(|e| e.eq_ignore_ascii_case(ending)) {
                maps.push(p);
            } else if p.is_dir() {
                folders.push(p);
            }
        }
    }
    maps.sort();
    maps
}

fn main() {
    let mut args = std::env::args().skip(1);
    let (game, name) = (args.next(), args.next().unwrap_or_default());
    let s4 = files::folder(GameId::S4).and_then(|f| wusel_game::rules::Rules::load(&f, true).ok()).map(std::sync::Arc::new);
    let book = Rulebook { s4, wl: None };
    for (id, short, place, ending) in [
        (GameId::S1, "s1", "", ""),
        (GameId::S2, "s2", "DATA", "wld"),
        (GameId::S3, "s3", "Map", "map"),
        (GameId::S4, "s4", "Map", "map"),
        (GameId::Wl, "wl", "maps", "wmf"),
    ] {
        if game.as_ref().is_some_and(|g| g != short) {
            continue;
        }
        let Some(folder) = files::folder(id) else { continue };
        let all = if id == GameId::S1 { vec!["8667715887436237-3.s1world".into(), "8667715887436237-8.s1world".into()] } else { maps(folder.join(place), ending) };
        let (mut count, mut starts, mut good, mut slowest) = (0, 0, 0, (0, String::new()));
        for path in all.iter().filter(|p| p.to_string_lossy().contains(&name)) {
            let Ok(map) = MapData::open(id, path) else { continue };
            let begun = Instant::now();
            let spots = match Spots::of(&map, &book) {
                Ok(s) => s,
                Err(e) => {
                    println!("{}: {e}", path.display());
                    continue;
                }
            };
            let took = begun.elapsed().as_millis();
            let own: Vec<_> = spots.own.iter().flatten().collect();
            // (the first tower does not stand exactly at the start of a map)
            let near = if matches!(id, GameId::S3 | GameId::S4) { 6 } else { 0 };
            let bad: Vec<_> = own.iter().filter(|s| !spots.room_within(***s, near)).collect();
            let room = spots.room.iter().filter(|r| **r).count() * 1000 / spots.room.len();
            let file = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
            count += 1;
            starts += own.len();
            good += own.len() - bad.len();
            slowest = slowest.max((took, file.clone()));
            if !name.is_empty() || took > 300 || !bad.is_empty() || room < 10 {
                println!("{file}: {}x{}, {took} ms, room {}.{} %, worth up to {:?}, starts {} without room {bad:?}", spots.width, spots.height, room / 10, room % 10, spots.worth.iter().max(), own.len());
            }
            if !name.is_empty() {
                let mut s = Setup::for_map(&map, "", "", Vec::new()).unwrap();
                s.starts.kind = wusel_match::starts::Kind::Free;
                let begun = Instant::now();
                println!("  settled {:?} in {} ms", s.settle(&spots, 1).map(|_| s.places.iter().map(|p| p.at).collect::<Vec<_>>()), begun.elapsed().as_millis());
            }
        }
        println!("{short}: {count} maps, {good} of {starts} starts have room, slowest {} ms ({})", slowest.0, slowest.1);
    }
}

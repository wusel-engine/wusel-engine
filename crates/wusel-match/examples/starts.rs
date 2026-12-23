//! Where people can begin on the installed maps, and how long it takes to find out:
//! `starts [game] [part of a map's name]`. Slow or strange maps only, unless a name is given.

use std::path::PathBuf;
use std::sync::LazyLock;
use std::time::{Duration, Instant};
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

/// What this program has computed so far, on all processors: other programs do not matter,
/// where the system tells (in hundredths of a second).
fn used() -> Duration {
    static BEGUN: LazyLock<Instant> = LazyLock::new(Instant::now);
    let told = std::fs::read_to_string("/proc/self/stat").ok().and_then(|s| {
        let mut parts = s.rsplit(')').next()?.split_whitespace().skip(11);
        Some(parts.next()?.parse::<u64>().ok()? + parts.next()?.parse::<u64>().ok()?)
    });
    told.map_or_else(|| BEGUN.elapsed(), |t| Duration::from_millis(t * 10))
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
        let (mut count, mut starts, mut good, mut all_ms, mut slowest) = (0, 0, 0, 0, (0, String::new()));
        for path in all.iter().filter(|p| p.to_string_lossy().contains(&name)) {
            let Ok(map) = MapData::open(id, path) else { continue };
            let (begun, clock) = (used(), Instant::now());
            let land = Setup::for_map(&map, "", "", Vec::new()).and_then(|s| s.empty_land(&map, &book));
            let made = (used() - begun).as_millis();
            let (land, spots) = match land.and_then(|l| Spots::of_land(&map, &l).map(|s| (l, s))) {
                Ok(s) => s,
                Err(e) => {
                    println!("{}: {e}", path.display());
                    continue;
                }
            };
            let (took, wait) = ((used() - begun).as_millis(), clock.elapsed().as_millis());
            // houses of the map that nobody has any more must not leave anything in the way
            let marks = land.s4().map_or(0, |g| g.world.flags.iter().filter(|f| **f & 0x18 != 0).count());
            let own: Vec<_> = spots.own.iter().flatten().collect();
            // (the first tower does not stand exactly at the start of a map)
            let near = if matches!(id, GameId::S3 | GameId::S4) { 6 } else { 0 };
            let bad: Vec<_> = own.iter().filter(|s| !spots.room_within(***s, near)).collect();
            let room = spots.room.iter().filter(|r| **r).count() * 1000 / spots.room.len();
            let file = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
            count += 1;
            all_ms += took;
            starts += own.len();
            good += own.len() - bad.len();
            slowest = slowest.max((took, file.clone()));
            if !name.is_empty() || took > 300 || marks > 0 || !bad.is_empty() || room < 10 {
                println!("{file}: {}x{}, {made} of {took} ms for the land, there after {wait}, {marks} marks, room {}.{} %, worth up to {:?}, starts {} without room {bad:?}", spots.width, spots.height, room / 10, room % 10, spots.worth.iter().max(), own.len());
            }
            if !name.is_empty() {
                let mut s = Setup::for_map(&map, "", "", Vec::new()).unwrap();
                s.starts.kind = wusel_match::starts::Kind::Free;
                let begun = used();
                println!("  settled {:?} in {} ms", s.settle(&spots, 1).map(|_| s.places.iter().map(|p| p.at).collect::<Vec<_>>()), (used() - begun).as_millis());
            }
        }
        println!("{short}: {count} maps, {} ms on average, {good} of {starts} starts have room, slowest {} ms ({})", all_ms / count.max(1), slowest.0, slowest.1);
    }
}

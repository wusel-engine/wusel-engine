// SPDX-License-Identifier: GPL-3.0-or-later

//! Matches with as many players as somebody wants, for the test `crowd` and the
//! example `crowd`.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Once};
use wusel_map::doc::Game;
use wusel_mapgen::Recipe;
use wusel_match::setup::{MapData, Setup, Tribe};
use wusel_match::starts::{Kind, Node, Spots};
use wusel_match::{GameId, Match, Rulebook, ai, files};

pub struct Crowd {
    pub map: MapData,
    pub setup: Setup,
    pub book: Rulebook,
}

fn computers() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        wusel_ai_s2::register();
        wusel_ai_s3::register();
        wusel_ai_wl::register();
    });
}

/// The map of Widelands with the most room to begin among the largest ones (this engine cannot
/// make any yet).
fn roomiest(folder: &Path) -> Option<MapData> {
    let (mut all, mut folders) = (Vec::new(), vec![folder.join("maps")]);
    while let Some(f) = folders.pop() {
        for p in std::fs::read_dir(&f).ok()?.flatten().map(|e| e.path()) {
            if p.extension().is_some_and(|e| e == "wmf") {
                let Ok(map) = MapData::open(GameId::Wl, &p) else { continue };
                let MapData::Wl(m) = &map else { continue };
                all.push((u64::from(m.info.width) * u64::from(m.info.height), p, map));
            } else if p.is_dir() {
                folders.push(p);
            }
        }
    }
    all.sort_by(|a, b| (b.0, &a.1).cmp(&(a.0, &b.1)));
    let room = |map: &MapData| Spots::of(map, &Rulebook::default()).map_or(0, |s| s.room.iter().filter(|r| **r).count());
    let best = all.into_iter().take(6).max_by_key(|(_, _, map)| room(map))?;
    eprintln!("{}", best.1.file_name().unwrap_or_default().display());
    Some(best.2)
}

/// The map side by side with itself until it is at least `size` nodes wide and high.
fn repeated(map: MapData, size: u16) -> MapData {
    let mut s = Setup::for_map(&map, "Crowd", "Host", files::installed()).unwrap();
    let times = |side: u16| size.div_ceil(side.max(1)).max(1);
    let (w, h) = s.repeat.size;
    if s.set_repeat(times(w), times(h), false) { map.repeated(&s.repeat).unwrap() } else { map }
}

/// Land with as much room as `size` says (nodes along a side), from the generator where it
/// can make some.
fn land(game: GameId, size: u16) -> Option<MapData> {
    let of = match game {
        GameId::S1 => {
            // (4, 6 and 8 are 128, 256 and 512 wide)
            let world = (4..8).find(|n| 32 << (n / 2) >= size).unwrap_or(8);
            return MapData::open(game, &PathBuf::from(format!("8667715887436237-{world}.s1world"))).ok();
        }
        GameId::Wl => return roomiest(&files::folder(game)?).map(|map| repeated(map, size)),
        GameId::S2 => Game::S2,
        GameId::S3 => Game::S3,
        GameId::S4 => Game::S4,
    };
    // (more than the generator makes is the same land several times)
    let made = (0..).map(|n| size.div_ceil(1 << n)).find(|s| *s <= 1024).unwrap();
    let mut recipe = Recipe::new(of, "quiet otter 7");
    recipe.set("size", i32::from(made)).unwrap();
    recipe.set("style", "continent").unwrap();
    let map = wusel_mapgen::generate(&recipe).unwrap();
    let bytes = wusel_map::formats::for_playing(&map.doc).unwrap();
    // (several tests may make the same at once)
    static NUMBER: AtomicU32 = AtomicU32::new(0);
    let number = NUMBER.fetch_add(1, Ordering::Relaxed);
    let path = PathBuf::from(std::env::var_os("CARGO_TARGET_TMPDIR").unwrap_or_else(|| std::env::temp_dir().into()))
        .join(format!("wusel-crowd-{}-{number}-{of:?}-{size}", std::process::id()));
    std::fs::write(&path, bytes).unwrap();
    let map = MapData::open(game, &path);
    let _ = std::fs::remove_file(&path);
    Some(if made < size { repeated(map.unwrap(), size) } else { map.unwrap() })
}

/// `players` computer players of `game` on large land; `None` if that needs files of the game and
/// it is not installed.
pub fn crowd(game: GameId, players: usize, size: u16) -> Option<Crowd> {
    computers();
    let folder = files::folder(game);
    if matches!(game, GameId::S4 | GameId::Wl) && folder.is_none() {
        eprintln!("skipped: no {}", game.title());
        return None;
    }
    let s4 = (game == GameId::S4).then(|| Arc::new(wusel_game::rules::Rules::load(folder.as_ref().unwrap(), true).unwrap()));
    let map = land(game, size)?;
    let mut setup = Setup::for_map(&map, "Crowd", "Host", files::installed()).unwrap();
    setup.starts.kind = Kind::Free;
    setup.set_places(players);
    let count = game.tribes().len();
    for (i, p) in setup.places.iter_mut().enumerate() {
        p.tribe = Some(Tribe { game, number: game.tribes()[i % count] });
        p.computer = p.tribe.and_then(ai::stand_in);
        assert!(p.computer.is_some(), "nobody plays {:?}", p.tribe);
    }
    Some(Crowd { map, setup, book: Rulebook { s4, wl: None } })
}

impl Crowd {
    pub fn begin(&self, seed: u64) -> Match {
        self.setup.begin(&self.map, None, &self.book, seed).unwrap_or_else(|e| panic!("{e}"))
    }
}

/// Where the first building of the player stands.
#[allow(dead_code)]
pub fn first_house(m: &Match, player: u8) -> Option<Node> {
    if let Some(g) = m.s2() {
        return g.players[usize::from(player) - 1].hq.map(|p| (p.x, p.y));
    }
    if let Some(g) = m.wl() {
        let (id, _) = g.things().find(|(id, t)| t.owner == player && g.as_building(*id).is_some())?;
        return g.as_building(id).map(|b| (b.at.x, b.at.y));
    }
    if let Some(g) = m.s3() {
        let (x, y) = g.buildings.iter().find(|b| b.player == player - 1)?.pos.xy();
        return Some((x as u16, y as u16));
    }
    let b = m.s4()?.entities.iter().find(|e| e.alive && e.owner == player && matches!(e.kind, wusel_game::entity::Kind::Building(_)))?;
    Some((b.pos.x as u16, b.pos.y as u16))
}

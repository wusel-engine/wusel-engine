// SPDX-License-Identifier: GPL-3.0-or-later

//! What a match of Settlers IV begins with and how it ended, the words a map brings along, and
//! maps for a quick match against the computer.

use std::path::{Path, PathBuf};
use wusel_formats::map::MapFile;
use wusel_game::script::Slot;
use wusel_match::{Changes, GameId};

/// A game to start from the menu.
#[derive(Clone, Debug, PartialEq)]
pub struct Launch {
    pub map: PathBuf,
    /// Campaign difficulty (0 easy, 1 normal, 2 hard).
    pub difficulty: u8,
    /// Free game: player slots (None = the map's own set-up).
    pub slots: Option<Vec<Slot>>,
    pub tribes: Vec<u8>,
    pub start_resources: Option<u8>,
    /// Free game mode (1 conflict, 2 cooperation, 3 economy, 5 free settle).
    pub mode: Option<u8>,
    /// Local split screen: the players of the further views (empty: one
    /// view; player 1 again: one tribe together).
    pub views: Vec<u8>,
    /// Changed numbers of buildings and units (never for campaign missions).
    pub changes: Changes,
}

/// A map of Settlers IV: a file of the game or of our editor, or made by its name.
pub fn open_map(path: &Path) -> anyhow::Result<MapFile> {
    match wusel_match::setup::MapData::open(GameId::S4, path).map_err(anyhow::Error::msg)? {
        wusel_match::setup::MapData::S4(map) => Ok(*map),
        _ => anyhow::bail!("{}: the land of another game", path.display()),
    }
}

/// The tribes to choose from for a quick match: the game's own, and with "More tribes" those of Settlers III, if that is
/// installed. Chance gives only the game's own.
pub fn quick_tribes() -> Vec<u8> {
    let more = crate::options::on("more_tribes") && wusel_match::files::folder(GameId::S3).is_some();
    GameId::S4.all_tribes().filter(|t| more || GameId::S4.tribes().contains(t)).collect()
}

/// A map for a quick free game ([`quick_maps`]).
#[derive(Clone, Debug)]
pub struct QuickMap {
    pub path: PathBuf,
    pub name: String,
    pub players: usize,
    /// Free game modes it allows (1 conflict, 2 cooperation, 3 economy, 5 free settle).
    pub modes: Vec<u8>,
    /// The map's own start resources 1..3.
    pub resources: u8,
    /// Slot 1's tribe when the map sets it (else the player picks one).
    pub fixed_tribe: Option<u8>,
}

/// How a match ended.
#[derive(Clone, Debug)]
pub struct GameResult {
    pub won: bool,
    /// The campaign and the number of its mission.
    pub campaign: Option<(&'static str, usize)>,
    pub tutorial: bool,
    pub title: String,
    /// The name of the text the map's script has for it.
    pub message: Option<String>,
    /// Seconds of the match until it was won or lost.
    pub decided: Option<u32>,
}

/// Title and task of a map: `title@task@text`, or `$NAME$` for one of the game's texts.
pub fn map_description(
    m: &MapFile,
    texts: Option<&wusel_formats::text::Texts>,
    german: bool,
) -> (String, String) {
    let read = |k: u32| -> String {
        m.chunk(k)
            .and_then(|c| m.unpack(c).ok())
            .map(|d| {
                let end = d.iter().position(|&b| b == 0).unwrap_or(d.len());
                let (s, _, _) = encoding_rs::WINDOWS_1252.decode(&d[..end]);
                s.trim().to_string()
            })
            .unwrap_or_default()
    };
    let c11 = read(11);
    let mut text = if german { c11.clone() } else { read(14) };
    if let Some(name) = c11.strip_prefix('$').and_then(|s| s.strip_suffix('$')) {
        let valid = !name.is_empty()
            && name.len() <= 125
            && name
                .bytes()
                .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_');
        if valid {
            let base = name.strip_suffix("_DESC").unwrap_or(name);
            if let Some(t) = texts.and_then(|t| t.by_name(&format!("{base}_DESC"))) {
                text = t.to_string();
            }
        }
    }
    let mut parts = text.splitn(3, '@');
    let title = parts.next().unwrap_or("").trim().to_string();
    let sub = parts.next().unwrap_or("").trim().to_string();
    if sub.is_empty() && !text.contains('@') {
        return (String::new(), title);
    }
    (title, sub)
}

/// What a quick match has to know of a map.
#[derive(Default)]
struct MapInfo {
    tribes: Vec<u8>,
    /// 1 to 3.
    resources: u8,
    /// Teams of the first set-up.
    teams: Option<Vec<u8>>,
    /// Who plays there in it: 0 open, 1 a person, 2 the computer.
    controls: Option<Vec<u8>>,
    game_type: u32,
    flags: u16,
    /// Nothing is there yet but land.
    empty: bool,
}

impl MapInfo {
    fn read(path: &Path) -> MapInfo {
        let Ok(m) = open_map(path) else { return MapInfo::default() };
        let g = m.general().ok();
        let tribes: Vec<u8> = m.players().unwrap_or_default().iter().map(|p| p.tribe.min(255) as u8).collect();
        let setup = m.chunks.iter().filter(|c| c.kind == 3 && c.subtype < 10).min_by_key(|c| c.subtype).and_then(|c| m.unpack(c).ok());
        let of = |at: usize, other: &dyn Fn(usize) -> u8| -> Option<Vec<u8>> {
            let d = setup.as_ref()?;
            Some((0..tribes.len()).map(|i| d.get(at + 2 * i).copied().unwrap_or_else(|| other(i))).collect())
        };
        let teams = of(0x21, &|i| i as u8).map(|all| all.into_iter().map(|t| if t > 8 { 0 } else { t }).collect());
        MapInfo {
            teams,
            controls: of(0x22, &|_| 2),
            resources: g.as_ref().map_or(2, |g| g.start_resources.clamp(1, 3) as u8),
            game_type: g.as_ref().map_or(0, |g| g.game_type),
            flags: g.as_ref().map_or(0, |g| g.flags),
            empty: !m.chunks.iter().any(|c| c.kind == 7 || c.kind == 8),
            tribes,
        }
    }

    /// Everybody chooses tribe and place, and nobody is there yet.
    fn is_free(&self) -> bool {
        self.flags & 0x006 == 0x002 && self.empty
    }

    /// Possible modes: conflict, cooperation, economy, free settle.
    fn modes(&self) -> [bool; 4] {
        let highest = self.teams.as_ref().and_then(|t| t.iter().max()).map(|&t| usize::from(t) + 1);
        let one = highest.unwrap_or(self.tribes.len()) <= 1;
        let together = self.game_type & 2 != 0;
        [!one && !together, together, self.flags & 0x010 != 0 && !one, one || self.is_free()]
    }

    /// One person can play it.
    fn solo(&self) -> bool {
        self.tribes.len() == 1 || self.is_free() || !self.controls.as_ref().is_some_and(|c| c.iter().skip(1).any(|&k| k == 1))
    }
}

/// The solo maps for a quick free game (a random first game, a
/// platform's mode page): free single-player maps for two or more players, no
/// developers' test maps (zz_*).
pub fn quick_maps(game_dir: &Path) -> Vec<QuickMap> {
    let mut maps: Vec<QuickMap> = wusel_formats::text::find_ci(&game_dir.join("Map"), "Singleplayer")
        .and_then(|d| std::fs::read_dir(d).ok())
        .into_iter()
        .flat_map(|rd| rd.flatten().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("map")))
        .filter(|p| {
            !p.file_name().is_some_and(|f| f.to_string_lossy().to_ascii_lowercase().starts_with("zz_"))
        })
        .filter_map(|p| {
            let i = MapInfo::read(&p);
            if !i.solo() || i.tribes.len() < 2 {
                return None;
            }
            let modes = i.modes().iter().zip([1u8, 2, 3, 5]).filter(|(ok, _)| **ok).map(|(_, m)| m).collect();
            let name = p.file_stem().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default();
            let fixed_tribe = i.tribes.first().copied().filter(|t| *t <= 4);
            Some(QuickMap { path: p, name, players: i.tribes.len(), modes, resources: i.resources, fixed_tribe })
        })
        .collect();
    maps.sort_by_key(|m| m.name.to_ascii_lowercase());
    maps
}

/// A quick free game when nothing was played yet: a random solo
/// map that allows conflict, the player against one computer opponent.
pub fn random_free_game(game_dir: &Path) -> Option<Launch> {
    let maps: Vec<QuickMap> = quick_maps(game_dir).into_iter().filter(|m| m.modes.contains(&1)).collect();
    if maps.is_empty() {
        return None;
    }
    let seed = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.subsec_nanos() as usize ^ d.as_secs() as usize);
    let map = &maps[seed % maps.len()];
    let n = map.players;
    let slots = (0..n)
        .map(|i| match i {
            0 => Slot { team: 1, kind: 1 },
            1 => Slot { team: 2, kind: 3 },
            _ => Slot { team: 0, kind: 0 },
        })
        .collect();
    // (chance gives nobody a tribe of another game)
    let all = GameId::S4.tribes();
    let tribes = (0..n).map(|i| all[(seed / 7 + i * 3) % all.len()]).collect();
    Some(Launch {
        map: map.path.clone(),
        difficulty: 0,
        slots: Some(slots),
        tribes,
        start_resources: Some(map.resources),
        mode: Some(1),
        views: Vec::new(),
        changes: crate::options::numbers(GameId::S4),
    })
}

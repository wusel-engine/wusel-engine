//! Savegames: a compressed snapshot of the whole game state (the same data
//! multiplayer uses for resyncs), with the rules hash and texture set.

use anyhow::{Context, Result, bail};
use wusel_game::rules::Rules;
use std::path::Path;
use wusel_match::{Match, Rulebook};
use wusel_match::ai::Crew;
use std::sync::Arc;

/// Files written up to 0.2.22: no format version; their layout is found
/// by trying the stored ones (`wusel_game::save_layout`).
const MAGIC_V1: &[u8; 8] = b"S4SAVE01";
/// Since 0.2.23: rules hash, texture set, [`wusel_game::SAVE_FORMAT`] and the
/// version of the game that wrote it.
const MAGIC: &[u8; 8] = b"S4SAVE02";

/// File extension of savegames.
pub const EXT: &str = "s4save";

/// Save slot path for a player-chosen name (characters that are not safe
/// in file names on Linux and Windows become `_`).
pub fn path_for(name: &str) -> std::path::PathBuf {
    let clean: String = name
        .trim()
        .chars()
        .map(|c| {
            if c.is_control() || "/\\:*?\"<>|".contains(c) {
                '_'
            } else {
                c
            }
        })
        .take(60)
        .collect();
    let clean = clean.trim_matches('.').trim();
    let clean = if clean.is_empty() { "savegame" } else { clean };
    crate::paths::saves_dir().join(format!("{clean}.{EXT}"))
}

/// Savegames of the other games' matches.
const MATCH_MAGIC: &[u8; 8] = b"WMATCH01";
pub const MATCH_EXT: &str = "wsave";

/// What a savegame has.
pub struct Loaded {
    pub game: Match,
    /// The computer players, with what they remember.
    pub crew: Crew,
    /// Of the ground of Settlers IV (else 0).
    pub texture_set: u32,
}

/// A match of any game. `crew`: what its computer players remember
/// ([`Crew::to_bytes`]).
pub fn save(path: &Path, m: &Match, crew: &[u8], texture_set: u32) -> Result<()> {
    match m.s4() {
        Some(_) => save_s4(path, m, crew, texture_set),
        None => save_match(path, m, crew),
    }
}

/// The savegame of any game. Those of Settlers IV need its rules.
pub fn load(path: &Path, book: impl Into<Rulebook>) -> Result<Loaded> {
    match is_match(path) {
        true => load_match(path),
        false => load_s4(path, book.into().s4.context("the files of Settlers IV are missing")?),
    }
}

/// The ending of a savegame of this match.
pub fn ext_of(m: &Match) -> &'static str {
    if m.s4().is_some() { EXT } else { MATCH_EXT }
}

/// (Settlers IV keeps its own format.)
fn save_match(path: &Path, m: &Match, crew: &[u8]) -> Result<()> {
    let mut out = MATCH_MAGIC.to_vec();
    let version = env!("CARGO_PKG_VERSION").as_bytes();
    out.push(version.len() as u8);
    out.extend_from_slice(version);
    out.extend_from_slice(&wusel_net::msg::compress(&bincode::serialize(&(m.to_bytes(), crew))?));
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d)?;
    }
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, out)?;
    std::fs::rename(&tmp, path)?;
    Ok(())
}

/// Whether a file is a savegame of a match of Settlers II or III.
pub fn is_match(path: &Path) -> bool {
    let mut first = [0; MATCH_MAGIC.len()];
    std::fs::File::open(path).and_then(|mut f| std::io::Read::read_exact(&mut f, &mut first)).is_ok() && first == *MATCH_MAGIC
}

fn load_match(path: &Path) -> Result<Loaded> {
    let d = std::fs::read(path).with_context(|| format!("reading {}", path.display()))?;
    let rest = d.strip_prefix(MATCH_MAGIC).with_context(|| format!("not a savegame: {}", path.display()))?;
    let (&n, rest) = rest.split_first().context("savegame is cut short (an incomplete copy?)")?;
    let (version, body) = rest.split_at_checked(n as usize).context("savegame is cut short (an incomplete copy?)")?;
    let state = wusel_net::msg::decompress(body).context("savegame is damaged")?;
    let (state, crew): (Vec<u8>, Vec<u8>) = bincode::deserialize(&state).context("savegame is damaged")?;
    let game = Match::from_bytes(&state, &Rulebook::default())
        .map_err(|e| anyhow::anyhow!("{e} (written by version {})", String::from_utf8_lossy(version)))?;
    Ok(Loaded { game, crew: Crew::from_bytes(&crew), texture_set: 0 })
}

/// Name shown in the save lists: the file name without extension.
pub fn display_name(path: &Path) -> String {
    path.file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default()
}

fn save_s4(path: &Path, m: &Match, crew: &[u8], texture_set: u32) -> Result<()> {
    let game = m.s4().context("not a match of Settlers IV")?;
    let body = wusel_net::lockstep::game_bytes(game);
    let mut out = Vec::with_capacity(body.len() + 24);
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&game.rules().hash.to_le_bytes());
    out.extend_from_slice(&texture_set.to_le_bytes());
    out.extend_from_slice(&wusel_game::SAVE_FORMAT.to_le_bytes());
    let version = env!("CARGO_PKG_VERSION").as_bytes();
    out.push(version.len() as u8);
    out.extend_from_slice(version);
    // since format 5: colours, computer players and changed numbers
    let players = bincode::serialize(&(m.extras(), crew))?;
    out.extend_from_slice(&(players.len() as u32).to_le_bytes());
    out.extend_from_slice(&players);
    out.extend_from_slice(&body);
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d)?;
    }
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, out)?;
    std::fs::rename(&tmp, path)?;
    Ok(())
}

fn load_s4(path: &Path, rules: Arc<Rules>) -> Result<Loaded> {
    let d = std::fs::read(path).with_context(|| format!("reading {}", path.display()))?;
    if d.len() < 20 || (&d[..8] != MAGIC && &d[..8] != MAGIC_V1) {
        bail!("not a savegame: {}", path.display());
    }
    let hash = u64::from_le_bytes(d[8..16].try_into().unwrap());
    let texture_set = u32::from_le_bytes(d[16..20].try_into().unwrap());
    let (format, mut body) = if &d[..8] == MAGIC {
        let format = d.get(20..24).map(|b| u32::from_le_bytes(b.try_into().unwrap()));
        let n = d.get(24).map_or(0, |&n| n as usize);
        let (Some(format), Some(version)) = (format, d.get(25..25 + n)) else {
            bail!("savegame is cut short (an incomplete copy?)");
        };
        if format > wusel_game::SAVE_FORMAT {
            bail!(
                "this savegame was made with a newer version ({}); this is {}: update the game to load it",
                String::from_utf8_lossy(version),
                env!("CARGO_PKG_VERSION")
            );
        }
        (format, &d[25 + n..])
    } else {
        // written up to 0.2.22: any of the old layouts
        (0, &d[20..])
    };
    let mut players = None;
    if format >= 5 {
        let cut = || body.split_first_chunk::<4>().and_then(|(n, r)| r.split_at_checked(u32::from_le_bytes(*n) as usize));
        let (block, rest) = cut().context("savegame is cut short (an incomplete copy?)")?;
        players = Some(bincode::deserialize::<(Vec<u8>, Vec<u8>)>(block).context("savegame is damaged")?);
        body = rest;
    }
    // the rules may be those of a running match; this one has its own changes
    let rules = wusel_match::changed_rules(&rules, &Default::default());
    let mut game = match wusel_net::lockstep::game_from_save(body, format, rules) {
        Ok((game, None)) => game,
        Ok((game, Some(from))) => {
            log::info!("savegame converted from the layout of {}", from.versions);
            game
        }
        Err(e) => {
            log::warn!("savegame {}: {e}", path.display());
            bail!("this savegame cannot be read (damaged, or made with a version this one does not know)");
        }
    };
    // FIRST_TICK_OF_NEW_OR_LOADED_GAME on the next tick.
    game.script_loaded_from_save();
    let mut game = Match::from(game);
    let mut crew = Crew::default();
    if let Some((extras, remembered)) = players {
        game.set_extras(&extras).map_err(anyhow::Error::msg)?;
        crew = Crew::from_bytes(&remembered);
    }
    // (only now it has the numbers that were changed for this match)
    if game.s4().is_some_and(|g| g.rules().hash != hash) {
        log::warn!("savegame was made with different game data (rules hash differs)");
    }
    Ok(Loaded { game, crew, texture_set })
}

const NET_MAGIC: &[u8; 8] = b"S4MPSV01";

/// Network game save: the roster (who sits where, by account) followed by
/// a normal savegame, so any of its players can host it again.
pub fn save_network(
    path: &Path,
    m: &Match,
    crew: &[u8],
    texture_set: u32,
    roster: &wusel_net::msg::Roster,
) -> Result<()> {
    let tmp = path.with_extension("part");
    save(&tmp, m, crew, texture_set)?;
    let inner = std::fs::read(&tmp)?;
    let r = bincode::serialize(roster)?;
    let mut out = Vec::with_capacity(inner.len() + r.len() + 12);
    out.extend_from_slice(NET_MAGIC);
    out.extend_from_slice(&(r.len() as u32).to_le_bytes());
    out.extend_from_slice(&r);
    out.extend_from_slice(&inner);
    std::fs::write(&tmp, out)?;
    std::fs::rename(&tmp, path)?;
    Ok(())
}

pub fn load_network(path: &Path, book: impl Into<Rulebook>) -> Result<(Loaded, wusel_net::msg::Roster)> {
    let d = std::fs::read(path).with_context(|| format!("reading {}", path.display()))?;
    if d.len() < 12 || &d[..8] != NET_MAGIC {
        bail!("not a network savegame: {}", path.display());
    }
    let n = u32::from_le_bytes(d[8..12].try_into().unwrap()) as usize;
    let raw = d.get(12..12 + n).context("corrupt savegame")?;
    // 0.2.41 and older saved the roster without members/archon
    let roster: wusel_net::msg::Roster = match bincode::deserialize(raw) {
        Ok(r) => r,
        Err(_) => bincode::deserialize::<wusel_net::msg::RosterV1>(raw)?.into(),
    };
    let tmp = path.with_extension("part");
    std::fs::write(&tmp, &d[12 + n..])?;
    let r = load(&tmp, book);
    let _ = std::fs::remove_file(&tmp);
    Ok((r?, roster))
}

/// Folder of network game saves.
pub fn network_dir() -> std::path::PathBuf {
    crate::paths::saves_dir().join("network")
}

#[cfg(test)]
mod tests {
    use super::*;
    use wusel_game::game::Game;
    use wusel_match::ai::Computer;

    /// Saves of another layout say which version made them, not "corrupt".
    #[test]
    fn other_versions_are_named() {
        let Some(d) = wusel_formats::install::find() else {
            return;
        };
        let rules = Arc::new(Rules::load(&d, false).unwrap());
        let map = wusel_formats::map::MapFile::open(&d.join("Map/Campaign/roman01.map")).unwrap();
        let g = Game::from_map(&map, rules.clone()).unwrap();
        let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../out/test-saves");
        let path = dir.join("versions.s4save");
        save(&path, &g.clone().into(), &[], 2).unwrap();
        let cur = std::fs::read(&path).unwrap();
        let err = |b: &[u8]| {
            std::fs::write(&path, b).unwrap();
            format!("{:#}", load(&path, rules.clone()).err().expect("must not load"))
        };
        // a newer layout
        let mut newer = cur.clone();
        newer[20..24].copy_from_slice(&(wusel_game::SAVE_FORMAT + 1).to_le_bytes());
        newer.splice(24..25 + cur[24] as usize, [5u8].into_iter().chain(*b"9.9.9"));
        assert!(err(&newer).contains("newer version (9.9.9)"), "{}", err(&newer));
        // an unversioned (0.2.22 or older) file whose body does not fit
        let mut old = MAGIC_V1.to_vec();
        old.extend_from_slice(&cur[8..20]);
        old.extend_from_slice(&wusel_net::lockstep::game_bytes(&g)[..100]);
        assert!(err(&old).contains("cannot be read"), "{}", err(&old));
        // an unversioned file of the current layout still loads
        let mut v1 = MAGIC_V1.to_vec();
        v1.extend_from_slice(&cur[8..20]);
        let body = &cur[25 + cur[24] as usize..];
        let players = u32::from_le_bytes(body[..4].try_into().unwrap()) as usize;
        v1.extend_from_slice(&body[4 + players..]);
        std::fs::write(&path, &v1).unwrap();
        assert!(load(&path, rules).is_ok());
    }

    /// The changed numbers of a match are in its savegame, whatever the rules
    /// it is loaded with had changed.
    #[test]
    fn changed_numbers_are_saved() {
        let Some(d) = wusel_formats::install::find() else {
            return;
        };
        let rules = Arc::new(Rules::load(&d, false).unwrap());
        let map = wusel_formats::map::MapFile::open(&d.join("Map/Campaign/roman01.map")).unwrap();
        let some = |boards| wusel_match::Changes([("woodcutter.cost.boards".to_owned(), boards)].into());
        let changed = wusel_match::changed_rules(&rules, &some(9));
        let other = wusel_match::changed_rules(&rules, &some(3));
        let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../out/test-saves");
        let path = dir.join("numbers.s4save");
        for (begun, boards) in [(&changed, 9), (&rules, 2)] {
            let g = Match::from(Game::from_map(&map, begun.clone()).unwrap());
            save(&path, &g, &[], 2).unwrap();
            for with in [&rules, &other] {
                let mut h = load(&path, with.clone()).unwrap().game;
                let r = h.s4().unwrap().rules();
                assert_eq!((r.hash, r.data.buildings[0][&1].boards), (begun.hash, boards));
                assert_eq!(h.changes(wusel_match::GameId::S4), g.changes(wusel_match::GameId::S4));
                h.step(&[]);
            }
        }
    }

    /// States written by older releases (`<version>[-f<format>]-<map>.bin` in
    /// `WUSEL_SAVE_FIXTURES`, default `.state/save-fixtures`: uncompressed
    /// bincode made by that release's own code) load and run on.
    #[test]
    fn old_releases_load() {
        let Some(d) = wusel_formats::install::find() else {
            return;
        };
        let dir = std::env::var_os("WUSEL_SAVE_FIXTURES").map(std::path::PathBuf::from).unwrap_or_else(|| {
            std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../.state/save-fixtures")
        });
        let Ok(rd) = std::fs::read_dir(&dir) else {
            return;
        };
        let rules = Arc::new(Rules::load(&d, false).unwrap());
        let mut files: Vec<_> = rd.flatten().map(|e| e.path()).collect();
        files.sort();
        let out = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../out/test-saves");
        std::fs::create_dir_all(&out).unwrap();
        for f in files {
            let raw = std::fs::read(&f).unwrap();
            let mut file = MAGIC_V1.to_vec();
            file.extend_from_slice(&rules.hash.to_le_bytes());
            file.extend_from_slice(&2u32.to_le_bytes());
            file.extend_from_slice(&wusel_net::msg::compress(&raw));
            let path = out.join("old-release.s4save");
            std::fs::write(&path, &file).unwrap();
            let mut g = load(&path, rules.clone()).unwrap_or_else(|e| panic!("{}: {e:#}", f.display())).game;
            for _ in 0..500 {
                g.step(&[]);
            }
            // and it saves and loads again in the current format
            save(&path, &g, &[], 2).unwrap();
            let h = load(&path, rules.clone()).unwrap().game;
            assert_eq!(g.state_hash(), h.state_hash(), "{}", f.display());
            eprintln!("{}: ok", f.display());
        }
    }

    #[test]
    fn save_load_roundtrip() {
        let Some(d) = wusel_formats::install::find() else {
            return;
        };
        let rules = Arc::new(Rules::load(&d, false).unwrap());
        let map = wusel_formats::map::MapFile::open(&d.join("Map/Campaign/roman01.map")).unwrap();
        let mut g = Match::from(Game::from_map(&map, rules.clone()).unwrap());
        // what the game's own state does not have
        let guest = Some(Computer::new("somebody's", 3));
        g.set_computer(2, guest.clone());
        g.set_colors(vec![5, 3]);
        for _ in 0..200 {
            g.step(&[]);
        }
        let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../out/test-saves");
        let path = dir.join("roundtrip.s4save");
        save(&path, &g, &Crew::default().to_bytes(), 2).unwrap();
        let Loaded { game: mut h, texture_set, .. } = load(&path, rules).unwrap();
        assert_eq!((texture_set, h.computer(2), h.color(1), h.color(2)), (2, guest, 5, 3));
        assert_eq!(g.state_hash(), h.state_hash());
        for _ in 0..200 {
            g.step(&[]);
            h.step(&[]);
        }
        assert_eq!(g.state_hash(), h.state_hash());
        assert!(load(&path, Rulebook::default()).err().unwrap().to_string().contains("Settlers IV"));
        eprintln!(
            "save size {} bytes",
            std::fs::metadata(&path).unwrap().len()
        );
    }
}

// SPDX-License-Identifier: GPL-3.0-or-later

//! The best lists of Settlers IV on Warpzone's leaderboards: one board for each season, list, map and tribe, in the
//! family `season` of the descriptor (`packaging/warpzone/wusel-engine.toml`).
//!
//! A board knows who reached how much, when, and the checksum of one file, which it keeps if it is small
//! enough. So a recording that is larger than that stays on the player's machine, and its entry says that there
//! is none. What the army was made of, and whether others have played the recording again, no board can tell.

use crate::accounts;
use anyhow::{Context, Result, ensure};
use std::path::{Path, PathBuf};
use warpzone_core::accounts::Accounts;
use warpzone_core::api::Api;
use warpzone_protocol::api::{BoardResponse, ScoreSubmit};
use wusel_engine::season::Lists;
use wusel_engine::updater::sha256_hex;
use wusel_match::season::{Army, Contest, Entry, List, TRIBES, order, result};

const FAMILY: &str = "season";
const RULES: &str = "stock";
/// The seasons are in the boards' names: those of Warpzone have a calendar of their own.
const ALL_TIME: &str = "all";
/// A board takes no larger file. (The server does not say how much it takes, this is what it is set to.)
const LARGEST: u64 = 512 << 10;

pub struct Boards;

fn board(season: &str, map: &str, list: List, tribe: u8) -> String {
    format!("{FAMILY}.{season}.{}.{map}.t{tribe}", list.name()).to_lowercase()
}

/// Whoever plays here, as Warpzone knows them.
fn api() -> Result<Api> {
    ensure!(crate::contact::allowed(), "nobody plays on Warpzone here");
    let who = Accounts::open().identity(&accounts::current())?;
    let api = Api::new(&warpzone_core::server_url(), who);
    api.login()?;
    Ok(api)
}

fn entries(b: BoardResponse, tribe: u8) -> Vec<Entry> {
    let own = b.me.map(|e| e.username);
    let entry = |e: warpzone_protocol::api::BoardEntry| Entry {
        own: own.as_ref() == Some(&e.username),
        name: e.username,
        tribe,
        result: e.value.clamp(0, u32::MAX.into()) as u32,
        at: e.submitted,
        recording: e.replay_hash.unwrap_or_default(),
        ..Entry::default()
    };
    b.entries.into_iter().map(entry).collect()
}

/// Everybody once, with the best of all their tribes.
fn together(mut all: Vec<Entry>) -> Vec<Entry> {
    all.sort_by(order);
    let mut names = std::collections::BTreeSet::new();
    all.retain(|e| names.insert(e.name.clone()));
    all
}

/// With the signs at the end, as the server wants it.
fn base64(bytes: &[u8]) -> String {
    const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for b in bytes.chunks(3) {
        let n = b.iter().fold(0u32, |n, &b| n << 8 | u32::from(b)) << (8 * (3 - b.len()));
        for i in 0..4 {
            out.push(if i <= b.len() { char::from(LETTERS[(n >> (18 - 6 * i) & 63) as usize]) } else { '=' });
        }
    }
    out
}

/// (it becomes the name of a file here)
fn is_checksum(text: &str) -> bool {
    text.len() == 64 && text.bytes().all(|b| b.is_ascii_hexdigit())
}

impl Lists for Boards {
    fn opened(&self) -> bool {
        crate::contact::allowed()
    }

    fn best(&self, season: &str, map: &str, list: List, tribe: Option<u8>) -> Result<Vec<Entry>> {
        let api = api()?;
        let mut all = Vec::new();
        for t in TRIBES.into_iter().filter(|t| tribe.is_none_or(|one| one == *t)) {
            all.extend(entries(api.board(crate::wz::GAME_ID, &board(season, map, list, t), RULES, ALL_TIME)?, t));
        }
        Ok(together(all))
    }

    fn enter(&self, c: &Contest, armies: &[Army; 2], recording: &Path) -> Result<()> {
        let api = api()?;
        let size = std::fs::metadata(recording)?.len();
        let fits = size <= LARGEST;
        if !fits {
            log::info!("{}: {size} bytes are too many for the list, it is entered without its recording", recording.display());
        }
        let data = fits.then(|| std::fs::read(recording)).transpose()?;
        let score = ScoreSubmit {
            value: result(armies[0].might, armies[1].might).into(),
            ruleset: RULES.into(),
            replay_hash: fits.then(|| sha256_hex(recording)).transpose()?,
            replay: data.map(|d| base64(&d)),
        };
        api.submit_score(crate::wz::GAME_ID, &board(&c.season, &c.map, c.list, c.tribe), &score)?;
        Ok(())
    }

    fn recording(&self, entry: &Entry) -> Result<PathBuf> {
        ensure!(is_checksum(&entry.recording), "there is no recording of it");
        let sum = entry.recording.to_lowercase();
        let folder = wusel_engine::paths::user_dir().join("lists");
        let file = folder.join(format!("{sum}.wuselmatch"));
        if sha256_hex(&file).is_ok_and(|s| s == sum) {
            return Ok(file);
        }
        let data = api()?.get_bytes_public(&format!("/replays/{sum}"), LARGEST)?;
        std::fs::create_dir_all(&folder).with_context(|| folder.display().to_string())?;
        wusel_files::replace(&file, &data).with_context(|| file.display().to_string())?;
        if sha256_hex(&file)? != sum {
            _ = std::fs::remove_file(&file);
            anyhow::bail!("the recording is damaged (checksum)");
        }
        Ok(file)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use warpzone_protocol::api::BoardEntry;
    use wusel_match::season::{MAPS, SEASON};

    /// The descriptor has the family, and every board has a name that the server takes.
    #[test]
    fn boards() {
        let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("../packaging/warpzone/wusel-engine.toml");
        let d: toml::Value = toml::from_str(&std::fs::read_to_string(file).unwrap()).unwrap();
        let family = d["leaderboards"].as_array().unwrap().iter().find(|b| b["id"].as_str() == Some(FAMILY)).unwrap();
        assert_eq!((family["kind"].as_str(), family["per_key"].as_bool()), (Some("score"), Some(true)));
        assert_eq!(d["features"]["leaderboards"].as_bool(), Some(true));
        let mut names = std::collections::BTreeSet::new();
        for map in MAPS {
            for list in List::ALL {
                for tribe in TRIBES {
                    let b = board(SEASON, map, list, tribe);
                    assert!(warpzone_protocol::names::valid_board_key(b.strip_prefix("season.").unwrap()), "{b}");
                    assert!(names.insert(b));
                }
            }
        }
        assert_eq!(board("preseason", "JSHKFBH0", List::Hghg, 4), "season.preseason.hghg.jshkfbh0.t4");
    }

    #[test]
    fn everybody_once() {
        let of = |name: &str, value, submitted| BoardEntry { rank: 1, username: name.into(), value, replay_hash: None, submitted };
        let b = |entries: Vec<BoardEntry>| BoardResponse {
            game: String::new(),
            board: String::new(),
            title: String::new(),
            kind: "score".into(),
            ruleset: RULES.into(),
            season: ALL_TIME.into(),
            entries,
            key: None,
            me: Some(of("Ben", 1, 1)),
        };
        let mut all = entries(b(vec![of("Ann", 50, 3), of("Ben", 40, 4)]), 0);
        all.extend(entries(b(vec![of("Ben", 50, 2), of("Cleo", -3, 1)]), 2));
        let all: Vec<_> = together(all).into_iter().map(|e| (e.name, e.tribe, e.result, e.own)).collect();
        assert_eq!(all, [("Ben".into(), 2, 50, true), ("Ann".into(), 0, 50, false), ("Cleo".into(), 2, 0, false)]);
    }

    #[test]
    fn letters() {
        let all = [("", ""), ("f", "Zg=="), ("fo", "Zm8="), ("foo", "Zm9v"), ("foobar", "Zm9vYmFy")];
        for (text, letters) in all {
            assert_eq!(base64(text.as_bytes()), letters);
        }
        assert_eq!(base64(&[0xfb, 0xff]), "+/8=");
        assert!(is_checksum(&"a0".repeat(32)) && !is_checksum("") && !is_checksum(&"../".repeat(21)));
    }
}

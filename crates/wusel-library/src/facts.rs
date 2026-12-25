// SPDX-License-Identifier: GPL-3.0-or-later

//! What a map file says about itself. Used by the builder of the list and to
//! check a file before it is installed.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::Path;
use wusel_catalog::{FORMATS, Ground, Land, Surface, format_of};
use wusel_match::GameId;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Facts {
    /// `s2`, `s3`, `s4`.
    pub game: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub author: Option<String>,
    pub width: u32,
    pub height: u32,
    pub players: u8,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub land: Option<Land>,
    pub single_player: bool,
    pub coop: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub needs: Option<String>,
    pub scripted: bool,
}

/// The short names of the games in ids, folders and `needs`.
pub fn game_name(game: GameId) -> &'static str {
    match game {
        GameId::S1 => "s1",
        GameId::S2 => "s2",
        GameId::S3 => "s3",
        GameId::S4 => "s4",
        GameId::Wl => "wl",
    }
}

pub fn game_of(name: &str) -> Option<GameId> {
    GameId::ALL.into_iter().find(|&g| game_name(g) == name)
}

/// Reads the whole map; `Err` says why it is none.
pub fn read(path: &Path) -> Result<Facts, String> {
    Ok(read_with_land(path)?.0)
}

/// Only what stands at its beginning, for collections of thousands.
pub fn glance(path: &Path) -> Result<Facts, String> {
    let format = format_of(path, &FORMATS).ok_or("not a map")?;
    let head = (format.head)(path)?;
    if head.width == 0 || head.height == 0 {
        return Err("no land".into());
    }
    Ok(Facts {
        game: game_name(format.game).into(),
        title: head.name,
        author: head.author,
        width: head.width,
        height: head.height,
        players: head.players,
        land: head.land,
        single_player: head.single_player,
        coop: head.coop,
        needs: head.needs,
        scripted: false,
    })
}

/// The facts and the land they were taken from.
pub fn read_with_land(path: &Path) -> Result<(Facts, Ground), String> {
    let format = format_of(path, &FORMATS).ok_or("not a map")?;
    let head = (format.head)(path)?;
    let ground = (format.ground)(path, true)?;
    if ground.cells.is_empty() {
        return Err("no land".into());
    }
    let s4 = (format.game == GameId::S4).then(|| wusel_formats::map::MapFile::open(path).ok()).flatten();
    let facts = Facts {
        game: game_name(format.game).into(),
        title: head.name.or_else(|| s4.as_ref().and_then(s4_title)),
        author: head.author,
        width: head.width,
        height: head.height,
        players: head.players,
        land: head.land.or_else(|| Some(ground.land())),
        single_player: head.single_player,
        coop: head.coop,
        needs: head.needs,
        scripted: s4.as_ref().is_some_and(|m| s4_text(m, S4_SCRIPT).is_some_and(|t| !t.trim().is_empty())),
    };
    Ok((facts, ground))
}

const S4_SCRIPT: u32 = 16;

fn s4_text(map: &wusel_formats::map::MapFile, kind: u32) -> Option<String> {
    let chunk = map.chunk(kind).filter(|c| c.unpacked_len.unwrap_or(0) < 1 << 20)?;
    let data = map.unpack(chunk).ok()?;
    let end = data.iter().position(|&b| b == 0).unwrap_or(data.len());
    // Only ASCII matters to those who ask for it; other letters are Windows'.
    Some(data[..end].iter().map(|&b| windows_1252(b)).collect())
}

/// Descriptions have the form `title@second title@text`.
fn s4_title(map: &wusel_formats::map::MapFile) -> Option<String> {
    let text = s4_text(map, wusel_formats::map::kind::QUEST_TEXT)?;
    let title = text.split_once('@')?.0.lines().next()?.trim().to_string();
    (!title.is_empty() && title.chars().count() <= 80 && !title.starts_with('$')).then_some(title)
}

/// Windows' Western letters; the five unused ones become a blank.
pub(crate) fn windows_1252(b: u8) -> char {
    const HIGH: [char; 32] = [
        '€', ' ', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', ' ', 'Ž', ' ', ' ', '‘', '’', '“', '”', '•',
        '–', '—', '˜', '™', 'š', '›', 'œ', ' ', 'ž', 'Ÿ',
    ];
    match b {
        0x80..=0x9f => HIGH[b as usize - 0x80],
        _ => b as char,
    }
}

/// A number for the land alone (kind of ground and height of every point).
/// Two maps with the same land have the same number even if one was saved
/// again with other texts, so official maps are recognised in a new dress.
pub fn land_number(game: &str, ground: &Ground) -> String {
    let mut hash = Sha256::new();
    hash.update(game.as_bytes());
    hash.update((ground.width as u32).to_le_bytes());
    let mut row = Vec::with_capacity(ground.width * 2);
    for cells in ground.cells.chunks(ground.width.max(1)) {
        row.clear();
        // the shade of water does not matter, its place does
        row.extend(cells.iter().flat_map(|c| [c.surface as u8, if c.surface == Surface::Water { 0 } else { c.height }]));
        hash.update(&row);
    }
    hex(&hash.finalize()[..16])
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

pub fn sha256_of(path: &Path) -> std::io::Result<String> {
    let mut hash = Sha256::new();
    std::io::copy(&mut std::fs::File::open(path)?, &mut hash)?;
    Ok(hex(&hash.finalize()))
}

/// To know a file again: its hash, or for one of gigabytes that of its size,
/// beginning and end.
pub(crate) fn number_of(path: &Path) -> std::io::Result<String> {
    use std::io::{Read, Seek, SeekFrom};
    const PART: u64 = 1 << 20;
    let mut file = std::fs::File::open(path)?;
    let size = file.metadata()?.len();
    if size <= 64 << 20 {
        return sha256_of(path);
    }
    let mut hash = Sha256::new();
    hash.update(size.to_le_bytes());
    std::io::copy(&mut (&mut file).take(PART), &mut hash)?;
    file.seek(SeekFrom::Start(size - PART))?;
    std::io::copy(&mut file, &mut hash)?;
    Ok(hex(&hash.finalize()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn games_have_names() {
        for g in GameId::ALL {
            assert_eq!(game_of(game_name(g)), Some(g));
        }
        assert_eq!(game_of("s9"), None);
    }

    #[test]
    fn letters() {
        assert_eq!([0x41, 0xe4, 0x80, 0x9f].map(windows_1252), ['A', 'ä', '€', 'Ÿ']);
    }
}

// SPDX-License-Identifier: GPL-3.0-or-later

//! A match goes on from what was recorded of it: from its last whole state, whichever release made
//! the recording. A state is converted to every newer layout (as in a savegame); orders would lead
//! elsewhere under other rules, and after a crash into the same one again. What is missing at the
//! end is said once.

use super::{Recording, seconds};
use crate::savegame::{self, Desk, Loaded};
use anyhow::Result;
use std::path::Path;
use wusel_match::{Match, Rulebook};

/// The match that the file at `path` is a recording of.
pub(crate) fn load(path: &Path) -> Result<Loaded> {
    let r = super::open(path)?;
    // (its savegame has the seats, and everybody has to be asked)
    anyhow::ensure!(!r.header.multiplayer, "{}", tr!("replay-goes-on-together"));
    let (mut game, lost) = last_state(&r, &super::rulebook(&r.header)?)?;
    let ours = r.header.is_ours();
    if !ours && let Some(g) = game.s4_mut() {
        // (as after a savegame: what the script sets up itself is there under these rules, too)
        g.script_loaded_from_save();
    }
    savegame::right_table(&mut game, false)?;
    let people = r.header.seats.iter().filter(|s| !s.2 && s.0 > 0).map(|s| (s.0, s.1.clone().unwrap_or_default())).collect();
    let desk = Desk { map: r.header.map.clone(), people, again: r.header.parent.is_some(), ..Desk::default() };
    let notice = notice((!ours).then_some(&r.header.version), seconds(lost.into(), &r.header.rules));
    Ok(Loaded { game, crew: Default::default(), texture_set: r.header.texture_set, desk, notice, file: None })
}

/// The last state that can be read, and how many ticks of the match came after it.
fn last_state(r: &Recording, book: &Rulebook) -> Result<(Match, u32)> {
    let film = &r.film;
    let read = |tick: &u32| {
        let packed = r.shelf.get(*tick)?;
        let state = wusel_net::msg::decompress(&packed)?;
        Match::from_bytes(&state, book).map_err(|e| log::warn!("the state of tick {tick}: {e}")).ok()
    };
    let mut ticks = film.states.clone();
    ticks.sort_unstable();
    let game = match ticks.iter().rev().find_map(read) {
        Some(game) => game,
        None => film.begin(book).map_err(|e| anyhow::anyhow!("replay: {e}"))?,
    };
    let lost = film.end.saturating_sub(game.tick());
    Ok((game, lost))
}

/// What the players are told when their match goes on: the release that played it if its rules were
/// others, and how many seconds are missing.
pub(crate) fn notice(version: Option<&String>, lost: u64) -> Option<String> {
    let rules = version.map(|v| tr!("match-other-rules", version = v.as_str()));
    let lost = (lost > 0).then(|| tr!("match-goes-on-before", time = super::clock(lost).as_str()));
    let lines: Vec<String> = rules.into_iter().chain(lost).collect();
    (!lines.is_empty()).then(|| lines.join(" "))
}

#[cfg(test)]
pub(super) mod tests {
    use super::super::{FileStore, KEYFRAME_TICKS, MAGIC, Recorder};
    use super::*;
    use wusel_s2::{
        State,
        data::Nation,
        geometry::{Pt, Size},
        ground::{Land, S2Ground, Surface},
        settings::{PlayerSetup, Settings},
    };

    /// A match that needs no files of a game.
    pub fn meadow() -> Match {
        meadow_of(64)
    }

    /// The same two players on a land of this size.
    pub fn meadow_of(size: u16) -> Match {
        let players = [Nation::Romans, Nation::Africans].map(PlayerSetup::human);
        let mut state = State::new(Land::S2(S2Ground::flat(Size::new(size, size), Surface::MEADOW)), &players, Settings::default()).unwrap();
        state.start(&[Some(Pt::new(16, 16)), Some(Pt::new(48, 48))]).unwrap();
        state.into()
    }

    /// The same file as a release with other rules has written it.
    fn of_another_release(path: &Path) {
        let file = std::fs::read(path).unwrap();
        let at = MAGIC.len() + 4;
        let n = u32::from_le_bytes(file[MAGIC.len()..at].try_into().unwrap()) as usize;
        let header: super::super::Header = serde_json::from_slice(&file[at..at + n]).unwrap();
        let header = super::super::Header { version: "0.4.7".into(), rules: "s2-0000".into(), ..header };
        let header = serde_json::to_vec(&header).unwrap();
        std::fs::write(path, [&file[..MAGIC.len()], &(header.len() as u32).to_le_bytes(), &header, &file[at + n..]].concat()).unwrap();
    }

    #[test]
    fn a_match_goes_on_from_its_recording() {
        let tmp = std::env::temp_dir().join(format!("wusel-onward-{}", std::process::id()));
        _ = std::fs::remove_dir_all(&tmp);
        let store = FileStore { dir: tmp.clone() };
        let seats = [(1, Some("Ann".to_owned()), false), (2, None, true)];
        for shared in [false, true] {
            let mut game = meadow();
            let mut rec = Recorder::start_with(&store, &game, shared, 0, "Meadow", &seats, false).unwrap();
            let path = rec.path.clone();
            let mut then = None;
            for t in 1..=KEYFRAME_TICKS + 100 {
                game.step(&[]);
                rec.tick(&[], &game);
                if t == KEYFRAME_TICKS {
                    then = Some(game.clone());
                }
            }
            drop(rec);
            if shared {
                assert!(savegame::load(&path, Rulebook::default()).is_err());
                continue;
            }
            let then = then.unwrap();
            for ours in [true, false] {
                if !ours {
                    of_another_release(&path);
                }
                let saved = savegame::load(&path, Rulebook::default()).unwrap();
                assert_eq!((saved.game.tick(), saved.game.state_hash()), (then.tick(), then.state_hash()));
                assert_eq!((saved.people(), saved.title(&path)), (vec![(1, "Ann".to_owned())], "Meadow".to_owned()));
                let notice = saved.notice.unwrap();
                assert_eq!(notice.contains("0.4.7"), !ours, "{notice}");
            }
            // and it is the same match: step by step as it went
            let mut again = savegame::load(&path, Rulebook::default()).unwrap().game;
            (0..100).for_each(|_| again.step(&[]));
            assert_eq!(again.state_hash(), game.state_hash());
        }
        _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn nothing_is_said_where_nothing_is_missing() {
        assert_eq!(notice(None, 0), None);
        assert!(notice(Some(&"0.4.7".into()), 0).is_some_and(|n| n.contains("0.4.7")));
        assert!(notice(None, 75).is_some_and(|n| n.contains("1:15")));
    }
}

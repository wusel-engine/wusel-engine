//! Which release a room or a recording of Warpzone is of, and by which rules it is played: the one
//! place that knows where Warpzone keeps it.
//!
//! What counts is `wusel_net::release`: the same rules and messages both understand, not the same
//! release. Rooms say it in their `metadata`. A recording's header has the rules as its `build`
//! ("the same on every platform of a release", which they are) beside the exact `game_version`.
//! When the SDK has a field for the rules in rooms, queue entries, results and replays, it goes in
//! here, [`word`] is what belongs into it, and older rooms are still read from the `metadata`.

use std::collections::BTreeMap;
use warpzone_protocol::api::RoomInfo;
use wusel_match::GameId;
use wusel_net::release::{Other, Release, Rules};

const RULES: &str = "rules";
const PROTOCOL: &str = "protocol";
const OLDEST: &str = "oldest";
/// The rules a room wants (a season, a tournament), as a [`word`].
const WANTS: &str = "wants";

type Metadata = BTreeMap<String, String>;

/// Into the metadata of a room we host.
pub fn tell(metadata: &mut Metadata, wants: Option<&str>) {
    let r = Release::own();
    metadata.insert(RULES.into(), r.rules.to_string());
    metadata.insert(PROTOCOL.into(), r.protocol.to_string());
    metadata.insert(OLDEST.into(), r.oldest.to_string());
    if let Some(w) = wants {
        metadata.insert(WANTS.into(), w.into());
    }
}

fn read(version: &str, metadata: &Metadata) -> Release {
    let number = |key: &str| metadata.get(key).and_then(|n| n.parse().ok()).unwrap_or(0);
    Release { version: version.into(), protocol: number(PROTOCOL), oldest: number(OLDEST), rules: metadata.get(RULES).map_or("", String::as_str).into() }
}

/// What the host of a room plays with. Older releases only say their version.
pub fn of_room(room: &RoomInfo) -> Release {
    read(&room.game_version, &room.metadata)
}

/// Whether this release can take part in the room; else what is needed.
pub fn check(room: &RoomInfo) -> Result<(), Other> {
    let (release, games) = (of_room(room), vec![crate::net::game_of(&room.metadata)]);
    let wanted = room.metadata.get(WANTS).is_none_or(|w| Release::own().rules.has(w));
    let why = Release::own().apart(&release, &games).or((!wanted).then_some(wusel_net::release::Why::Rules));
    why.map_or(Ok(()), |why| Err(Other { release, why, games }))
}

/// One word for the rules of a match of these games: for ladders, seasons and tournaments.
pub fn word(games: &[GameId]) -> Option<String> {
    Rules::own().word(games)
}

/// The `build` of a recording's header.
pub fn build(rules: &str) -> String {
    if rules.is_empty() { wusel_engine::online::VERSION.into() } else { rules.into() }
}

/// The rules in a recording's header; empty if it does not say them.
pub fn rules_of(version: &str, build: &str) -> String {
    if build == version { String::new() } else { build.into() }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn room(version: &str, metadata: Metadata) -> RoomInfo {
        let json = serde_json::json!({
            "id": "r", "game": "wusel-engine", "game_version": version, "name": "n", "host": "h", "players": 1, "max_players": 4,
            "visibility": "public", "entry": "open", "audience": {}, "ranked": false, "staged": false, "metadata": metadata,
            "members": [], "created": 0
        });
        serde_json::from_value(json).unwrap()
    }

    #[test]
    fn a_room_says_what_it_is_played_with() {
        let mut m = crate::net::about("Aztec", GameId::S3);
        assert!(m.iter().map(|(k, v)| k.len() + v.len()).sum::<usize>() < 400, "{m:?}");
        // another release with the same rules, and one with others for this game only
        assert_eq!(check(&room("9.9.9", m.clone())), Ok(()));
        assert_eq!(of_room(&room("9.9.9", m.clone())).rules, Rules::own());
        let own = m[RULES].clone();
        let mut other = Rules::own();
        *other.0.get_mut("s3").unwrap() += 1;
        m.insert(RULES.into(), other.to_string());
        let e = check(&room("9.9.9", m.clone())).unwrap_err();
        assert_eq!((e.release.version.as_str(), e.games.as_slice()), ("9.9.9", &[GameId::S3][..]));
        m.insert("game".into(), (GameId::S4 as u8).to_string());
        assert_eq!(check(&room("9.9.9", m.clone())), Ok(()));
        // one that wants rules we do not have
        m.insert(RULES.into(), own);
        m.insert(WANTS.into(), other.word(&[GameId::S3]).unwrap());
        assert!(check(&room("9.9.9", m)).is_err());
        // those of today only with their own release
        let old: Metadata = [("map".to_string(), "Aztec".to_string())].into();
        assert_eq!(check(&room(wusel_engine::online::VERSION, old.clone())), Ok(()));
        assert!(check(&room("0.0.1", old)).is_err());
    }

    #[test]
    fn recordings() {
        let w = word(&[GameId::S2, GameId::S4]).unwrap();
        assert_eq!(rules_of("0.5.1", &build(&w)), w);
        assert_eq!(rules_of("0.5.1", "0.5.1"), "");
        // (what the SDK takes for a build)
        assert!(w.len() <= 64 && w.bytes().all(|b| b.is_ascii_alphanumeric() || b".-_+".contains(&b)));
    }
}

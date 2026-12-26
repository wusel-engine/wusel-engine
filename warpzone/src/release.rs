//! Which release a room or a recording of Warpzone is of, and by which rules it is played: the one
//! place that knows where Warpzone keeps it.
//!
//! What counts is `wusel_net::release`: the same rules and messages both understand, not the same
//! release. It is said twice:
//!
//! - as Warpzone's **rules numbers**, on servers that take a list of them. Ours are the *stamps*
//!   (`wusel_net::release::stamp`), one for every game and every mix of games. A release is
//!   published with all of them ([`introduce`] tells the same to the server we play on), a room, a
//!   place in the queue and a recording have the one of their match ([`play`]). So the server
//!   lets nobody in who cannot play along, says what is needed ([`refused`]), pairs the right
//!   people, keeps a release for every number, and the launcher starts the right one;
//! - in a room's `metadata`: the rules of all games of its host and the protocol it speaks. That
//!   is all there is on older servers, and what releases read that know no rules numbers. A
//!   recording's header has the rules as its `build` too ("the same on every platform of a
//!   release", which they are).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use warpzone_core::api::Api;
use warpzone_core::client::Client;
use warpzone_protocol::api::{ReleaseEntry, RoomInfo};
use wusel_match::GameId;
use wusel_net::release::{Other, Release, Rules, Why, games_of, stamp, stamps};

const RULES: &str = "rules";
const PROTOCOL: &str = "protocol";
const OLDEST: &str = "oldest";
/// The rules a room wants (a season, a tournament), as a [`word`].
const WANTS: &str = "wants";

/// Servers that understand more than one rules number say so.
const LISTS: &str = "rules_lists";

type Metadata = BTreeMap<String, String>;

/// Tells the server, after logging in, what this release can play. The launcher and `wz publish`
/// know the same list.
pub fn introduce(client: &mut Client) {
    let lists = !client.is_offline() && client.api().info().is_ok_and(|i| i.features.iter().any(|f| f == LISTS));
    client.set_rules(if lists { stamps() } else { Vec::new() });
}

/// What the next room or place in the queue is for, or the room we are the host of.
pub fn play(client: &mut Client, games: &[GameId]) {
    if let Some(s) = word(games).map(|w| stamp(&w)).filter(|s| !client.rules().is_empty() && client.playing_rules() != Some(s.as_str())) {
        client.select_rules(&s);
    }
}

/// The same as a guest: whoever goes on as the host opens a room for the same match.
pub fn follow(client: &mut Client, room: &RoomInfo) {
    match &room.rules {
        _ if client.is_host() => {}
        Some(s) if client.rules().contains(s) => client.select_rules(s),
        _ => play(client, &[crate::net::game_of(&room.metadata)]),
    }
}

/// The server did not let us into a room: it is played by rules that we do not have.
pub fn refused(client: &Client, stamp: &str, version: &str) -> anyhow::Error {
    // Warpzone keeps the newest release with a number, not the one of every host
    let kept = kept(&client.api(), stamp);
    if let Some(v) = &kept {
        LAUNCHER.lock().unwrap().insert(v.clone());
    }
    anyhow::Error::new(other(stamp, Release::named(&kept.unwrap_or_else(|| version.into()))))
}

fn other(stamp: &str, release: Release) -> Other {
    let ours = stamp.rsplit_once('.').is_some_and(|(word, _)| Rules::own().has(word));
    Other { release, why: if ours { Why::Messages } else { Why::Rules }, games: games_of(stamp) }
}

/// The releases of hosts whose matches the launcher can join: it fetches what they need.
static LAUNCHER: Mutex<BTreeSet<String>> = Mutex::new(BTreeSet::new());

/// What to do about such a release (`Platform::release_advice`).
pub fn advice(version: &str) -> Option<String> {
    let can = cfg!(not(target_os = "android")) && LAUNCHER.lock().unwrap().contains(version);
    can.then(|| tr!("release-launcher"))
}

/// For the list of rooms: which of those that we cannot join the launcher can. (Asks the server.)
pub fn look_at(api: &Api, rooms: &[RoomInfo]) {
    for r in rooms.iter().filter(|r| check(r).is_err()) {
        let Some(stamp) = &r.rules else { continue };
        if !LAUNCHER.lock().unwrap().contains(&r.game_version) && kept(api, stamp).is_some() {
            LAUNCHER.lock().unwrap().insert(r.game_version.clone());
        }
    }
}

/// The newest release with this number that Warpzone still has.
fn kept(api: &Api, stamp: &str) -> Option<String> {
    static ALL: Mutex<Option<(Instant, Vec<ReleaseEntry>)>> = Mutex::new(None);
    let mut all = ALL.lock().unwrap();
    if all.as_ref().is_none_or(|a| a.0.elapsed() > Duration::from_secs(300)) {
        *all = Some((Instant::now(), api.releases(crate::wz::GAME_ID).unwrap_or_default()));
    }
    all.as_ref()?.1.iter().find(|r| r.kept && r.rules.iter().any(|x| x == stamp)).map(|r| r.version.clone())
}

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
    if let Some(s) = &room.rules {
        if !stamps().contains(s) {
            return Err(other(s, of_room(room)));
        }
        if !room.metadata.contains_key(RULES) {
            return Ok(());
        }
    }
    let (release, games) = (of_room(room), vec![crate::net::game_of(&room.metadata)]);
    let wanted = room.metadata.get(WANTS).is_none_or(|w| Release::own().rules.has(w));
    let why = Release::own().apart(&release, &games, false).or((!wanted).then_some(Why::Rules));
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

/// Its rules number, for the launcher and the website.
pub fn number(rules: &str) -> Option<String> {
    (!rules.is_empty()).then(|| stamp(rules))
}

/// The rules in a recording's header; empty if it does not say them.
pub fn rules_of(version: &str, build: &str) -> String {
    if build == version { String::new() } else { build.into() }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn numbered(version: &str, stamp: &str, metadata: Metadata) -> RoomInfo {
        RoomInfo { rules: Some(stamp.into()), ..room(version, metadata) }
    }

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
    fn a_room_with_a_number() {
        let (ours, m) = (number(&word(&[GameId::S3]).unwrap()).unwrap(), crate::net::about("Aztec", GameId::S3));
        assert_eq!(check(&numbered("9.9.9", &ours, m.clone())), Ok(()));
        // who says nothing but the number, says enough
        assert_eq!(check(&numbered("9.9.9", &ours, Metadata::new())), Ok(()));
        // the server lets nobody in who does not have it, whatever else the room says
        let e = check(&numbered("9.9.9", "s3-0123456789abcdef.19", m.clone())).unwrap_err();
        assert_eq!((e.release.version.as_str(), e.why, e.games), ("9.9.9", Why::Rules, vec![GameId::S3]));
        let e = check(&numbered("9.9.9", "mixed.s2.s4-0123456789abcdef.19", m.clone())).unwrap_err();
        assert_eq!((e.why, e.games), (Why::Rules, vec![GameId::S2, GameId::S4]));
        // our rules, but messages of another time
        let later = format!("{}.99", word(&[GameId::S3]).unwrap());
        assert_eq!(check(&numbered("9.9.9", &later, m.clone())).unwrap_err().why, Why::Messages);
        // and the metadata still counts: a match that wants other rules
        let mut wants = m;
        wants.insert(WANTS.into(), "s3-0123456789abcdef".into());
        assert!(check(&numbered("9.9.9", &ours, wants)).is_err());
    }

    #[test]
    fn what_warpzone_takes() {
        let all = stamps();
        assert!(warpzone_protocol::api::valid_rules_list(&all), "{all:?}");
        for g in GameId::ALL {
            assert!(all.contains(&number(&word(&[g]).unwrap()).unwrap()));
        }
        assert_eq!(advice("9.9.9"), None);
    }

    #[test]
    fn recordings() {
        let w = word(&[GameId::S2, GameId::S4]).unwrap();
        assert_eq!(rules_of("0.5.1", &build(&w)), w);
        assert_eq!(rules_of("0.5.1", "0.5.1"), "");
        assert!(stamps().contains(&number(&w).unwrap()) && number("").is_none());
        // (what the SDK takes for a build)
        assert!(w.len() <= 64 && w.bytes().all(|b| b.is_ascii_alphanumeric() || b".-_+".contains(&b)));
    }
}

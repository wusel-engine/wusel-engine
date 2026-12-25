//! Warpzone friends in the multiplayer screens: the friend list with who is
//! online and in which Wusel Engine game, requests both ways, adding a friend by
//! name or friend code, and joining a friend's game. It rides on the room
//! browser's Warpzone session (net.rs `Browser`), which also sets our
//! presence ("playing Wusel Engine") while the screens are open.

use std::collections::BTreeMap;
use warpzone_protocol::api::{FriendList, RoomInfo, Visibility};

pub use wusel_engine::online::friends::{Friend, FriendRoom, Op, View};

/// A friend's name as the server lists it (with the server for one on
/// another Warpzone server).
fn full(name: &str, server: &Option<String>) -> String {
    match server {
        Some(s) if !s.is_empty() => format!("{name}@{s}"),
        _ => name.to_string(),
    }
}

/// The next one whose account's age is to be asked for: those who want something from us first.
/// (Of somebody on another server only that one knows it.)
pub fn unknown(list: &FriendList, since: &BTreeMap<String, i64>) -> Option<String> {
    let asking = list.incoming.iter().map(|r| (&r.username, &r.server));
    let all = asking.chain(list.friends.iter().map(|f| (&f.username, &f.server)));
    all.filter(|(_, server)| server.is_none()).map(|(name, _)| name).find(|n| !since.contains_key(*n)).cloned()
}

/// The view from the server's friend list and the room list, and when the accounts were made as
/// far as it is known.
pub fn view(list: &FriendList, rooms: &[RoomInfo], code: Option<String>, game: &str, since: &BTreeMap<String, i64>) -> View {
    let age = |name: &str| since.get(name).copied().unwrap_or(0);
    let mut friends: Vec<Friend> = list
        .friends
        .iter()
        .map(|f| {
            let room = rooms
                .iter()
                .filter(|r| r.game == game && r.visibility != Visibility::Unlisted && !r.ranked)
                .filter(|r| r.server.is_none() || r.server == f.server)
                .find(|r| r.host == f.username || r.members.iter().any(|m| m == &f.username))
                .map(|r| FriendRoom {
                    id: r.id.clone(),
                    map: r.metadata.get("map").cloned().unwrap_or_default(),
                    players: r.players,
                    max_players: r.max_players,
                    version: r.game_version.clone(),
                    release: Some(crate::release::of_room(r)),
                    game: crate::net::game_of(&r.metadata),
                });
            let in_this_game = f.online && (f.game.as_deref() == Some(game) || room.is_some());
            Friend {
                name: full(&f.username, &f.server),
                online: f.online,
                in_this_game,
                other_game: f.game.clone().filter(|g| f.online && g != game),
                room,
                since: age(&full(&f.username, &f.server)),
            }
        })
        .collect();
    friends.sort_by(|a, b| {
        (b.room.is_some(), b.online, a.name.to_lowercase()).cmp(&(a.room.is_some(), a.online, b.name.to_lowercase()))
    });
    View {
        friends,
        incoming: list.incoming.iter().map(|r| (r.id, full(&r.username, &r.server))).collect(),
        outgoing: list.outgoing.iter().map(|r| (r.id, full(&r.username, &r.server))).collect(),
        code,
        since: list.incoming.iter().map(|r| full(&r.username, &r.server)).map(|n| (n.clone(), age(&n))).collect(),
    }
}

/// Carry out `op`; the line to show.
pub fn run(api: &warpzone_core::api::Api, op: &Op) -> String {
    match op {
        Op::Add(who) => {
            let who = who.trim();
            // a friend code is letters and digits only; a name may be one too:
            // try the name first, then the code
            let by_name = api.friend_request(who);
            let r = match by_name {
                Ok(r) => Ok(r),
                Err(_) if who.chars().all(|c| c.is_ascii_alphanumeric()) => {
                    api.friend_request_by_code(&who.to_ascii_uppercase())
                }
                Err(e) => Err(e),
            };
            match r {
                Ok(r) if r.status == "friends" => tr!("friends-now", name = who),
                Ok(_) => tr!("friends-request-sent", name = who),
                Err(e) => tr!("friends-error", error = e.to_string().as_str()),
            }
        }
        Op::Answer(id, accept) => match api.answer_friend_request(*id, *accept) {
            Ok(_) if *accept => tr!("friends-accepted"),
            Ok(_) => tr!("friends-declined"),
            Err(e) => tr!("friends-error", error = e.to_string().as_str()),
        },
        Op::Remove(name) => match api.remove_friend(name.split('@').next().unwrap_or(name)) {
            Ok(_) => tr!("friends-removed", name = name.as_str()),
            Err(e) => tr!("friends-error", error = e.to_string().as_str()),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use warpzone_protocol::api::{FriendInfo, FriendRequestInfo};

    fn room(id: &str, host: &str, members: &[&str], vis: Visibility) -> RoomInfo {
        let mut r: RoomInfo = serde_json::from_value(serde_json::json!({
            "id": id, "game": "wusel-engine", "game_version": env!("CARGO_PKG_VERSION"), "name": "x", "host": host,
            "players": members.len(), "max_players": 4, "visibility": "public", "entry": "open",
            "audience": {}, "ranked": false, "staged": false, "metadata": {"map": "Big"}, "members": members, "created": 0
        }))
        .expect("room json");
        r.visibility = vis;
        r
    }

    #[test]
    fn friends_and_their_rooms() {
        crate::test_platform();
        let f = |n: &str, online: bool, game: Option<&str>| FriendInfo {
            username: n.into(),
            server: None,
            since: 0,
            online,
            game: game.map(String::from),
        };
        let list = FriendList {
            friends: vec![f("zoe", false, None), f("ann", true, Some("wusel-engine")), f("bob", true, Some("tetrinet")), f("cid", true, Some("wusel-engine"))],
            incoming: vec![FriendRequestInfo { id: 7, username: "dan".into(), server: None, created: 0 }],
            outgoing: vec![],
            blocks: vec![],
            appear_offline: false,
        };
        let rooms = vec![
            room("r1", "cid", &["cid", "eve"], Visibility::Friends),
            room("r2", "ann", &["ann"], Visibility::Unlisted),
        ];
        // who asks us comes first, and everybody only once
        let mut since = BTreeMap::new();
        let mut asked = Vec::new();
        while let Some(name) = unknown(&list, &since) {
            since.insert(name.clone(), if name == "bob" { 0 } else { 1_700_000_000 + asked.len() as i64 });
            asked.push(name);
        }
        assert_eq!(asked, ["dan", "zoe", "ann", "bob", "cid"]);
        let v = view(&list, &rooms, Some("ABCD2345".into()), "wusel-engine", &since);
        assert_eq!(v.friends.iter().map(|f| f.since).collect::<Vec<_>>(), [1_700_000_004, 1_700_000_002, 0, 1_700_000_001]);
        assert_eq!(v.since, [("dan".to_string(), 1_700_000_000)].into());
        let names: Vec<&str> = v.friends.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(names, ["cid", "ann", "bob", "zoe"]);
        assert_eq!(v.friends[0].room.as_ref().map(|r| r.id.as_str()), Some("r1"));
        assert!(v.friends[0].room.as_ref().unwrap().playable());
        // a code room is not joinable from the list
        assert!(v.friends[1].room.is_none() && v.friends[1].in_this_game);
        assert_eq!(v.friends[2].other_game.as_deref(), Some("tetrinet"));
        assert!(!v.friends[3].online);
        assert_eq!(v.incoming, vec![(7, "dan".to_string())]);
    }
}

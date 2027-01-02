// SPDX-License-Identifier: GPL-3.0-or-later

//! Two people in a lobby have different maps under one name: everybody plays
//! the host's, and nobody takes the other one for it. For every installed game.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use wusel_library::{Folders, fingerprint};
use wusel_match::setup::{Device, MapData, Setup, Wish};
use wusel_match::{GameId, Rulebook, files};
use wusel_net::lobby::HostLobby;
use wusel_net::lockstep::GuestSession;
use wusel_net::transport::loopback::{Endpoint, Hub};

/// Two maps of a game that can be read, as single files.
fn two_maps(game: GameId) -> Option<[PathBuf; 2]> {
    let (place, ending) = match game {
        GameId::S1 => return None,
        GameId::S2 => ("DATA/MAPS3", "wld"),
        GameId::S3 => ("Map/MULTI", "map"),
        GameId::S4 => ("Map/Multiplayer", "map"),
        GameId::Wl => ("maps", "wmf"),
    };
    let (mut maps, mut open) = (Vec::new(), vec![files::folder(game)?.join(place)]);
    while let Some(folder) = open.pop() {
        for p in std::fs::read_dir(folder).ok()?.flatten().map(|e| e.path()) {
            if p.is_dir() {
                open.push(p);
            } else if p.extension().is_some_and(|e| e.eq_ignore_ascii_case(ending)) {
                maps.push(p);
            }
        }
    }
    maps.sort();
    let mut good = maps.into_iter().filter(|p| MapData::open(game, p).is_ok_and(|m| Setup::for_map(&m, "", "", vec![game]).is_ok_and(|s| s.places.len() > 1)));
    Some([good.next()?, good.next()?])
}

/// The match as the guest gets it from the host of this map: number of the map, and the state.
fn played(game: GameId, path: &Path, name: &str, book: &Rulebook) -> (u64, u64) {
    let map = MapData::open(game, path).unwrap();
    let mut setup = Setup::for_map(&map, name, "host", files::installed()).unwrap();
    setup.map.checksum = fingerprint(path);
    setup.apply(0, Wish::Join { local: 0, name: "Anna".into(), device: Device::Mouse });
    let hub = Hub::new(30);
    let mut lobby = HostLobby::new(Endpoint { id: 1, hub: hub.clone() }, setup);
    hub.borrow_mut().join(1, 2);
    let mut guest = GuestSession::new(Endpoint { id: 2, hub: hub.clone() }, 1, "test", book.clone());
    for _ in 0..50 {
        hub.borrow_mut().advance(10);
        lobby.poll(|_, _| Some("Bruno".into()));
        guest.poll();
    }
    let told = guest.lobby.as_ref().expect("the lobby").map.clone();
    assert_eq!((told.game, told.name.as_str()), (game, name));
    let begun = lobby.setup.begin(&map, Some(path), book, 7).unwrap();
    let mut host = lobby.start(begun, 2);
    for _ in 0..3000 {
        hub.borrow_mut().advance(10);
        host.poll();
        if host.can_tick() && host.game.tick() < 50 {
            host.tick();
        }
        guest.poll();
        while guest.game.as_ref().is_some_and(|g| g.tick() < 50) && guest.try_tick() {}
        if host.game.tick() == 50 && guest.game.as_ref().is_some_and(|g| g.tick() == 50) {
            break;
        }
    }
    let theirs = guest.game.as_ref().expect("the match came");
    assert_eq!((theirs.tick(), theirs.state_hash()), (50, host.game.state_hash()), "{game:?}");
    (told.checksum, theirs.state_hash())
}

#[test]
fn the_hosts_map_whatever_it_is_called() {
    let s4 = files::folder(GameId::S4).map(|f| Arc::new(wusel_game::rules::Rules::load(&f, true).unwrap()));
    let book = Rulebook { s4, ..Rulebook::default() };
    let root = std::env::temp_dir().join(format!("wusel-same-name-{}", std::process::id()));
    for game in GameId::ALL {
        let Some([hosts, other]) = two_maps(game) else {
            eprintln!("skipped: {game:?}");
            continue;
        };
        let ending = hosts.extension().unwrap().to_string_lossy().into_owned();
        let at = |name: &str| root.join(format!("{game:?}")).join(format!("{name}.{ending}"));
        std::fs::create_dir_all(at("").parent().unwrap()).unwrap();
        // the guest has another map of that name, and the host's under another one
        std::fs::copy(&other, at("Isle")).unwrap();
        let ((sum, state), (other_sum, other_state)) = (played(game, &hosts, "Isle", &book), played(game, &other, "Isle", &book));
        assert!(sum != 0 && sum != other_sum && state != other_state, "{game:?}");
        let folders = Folders { maps: root.join("library"), data: root.join("data"), games: None };
        assert_eq!(folders.find_map(&[at("Isle")], sum), None, "{game:?}: the same name is not the same map");
        std::fs::copy(&hosts, at("Mine")).unwrap();
        assert_eq!(folders.find_map(&[at("Isle"), at("Mine")], sum), Some(at("Mine")), "{game:?}");
        println!("{game:?}: {sum:016x} is not {other_sum:016x}");
    }
    _ = std::fs::remove_dir_all(&root);
}

//! Multiplayer over Warpzone (`WarpzoneOnline`, the engine's `Online`):
//! rooms, the room list, friends, ranked matches, spectators, mods. Setup
//! blocks (the menu runs it on a background thread). The server comes from
//! WARPZONE_SERVER, the player name from WUSEL_NAME.

use wusel_engine::platform;
use wusel_engine::session::Session;
use wusel_mapkeys::MapKey;
use anyhow::{Context, Result, bail};
use wusel_match::setup::Setup;
use wusel_match::{GameId, Rulebook};
use wusel_net::lobby::HostLobby;
use wusel_net::lockstep::{GuestSession, Host};
use wusel_net::transport::{NetEvent, Transport};
use crate::contact;
use crate::wz::WzTransport;
use warpzone_protocol::names;
use wusel_engine::online::{Browser, BrowserMsg, Caps, HostMap, HostVis, Online, RankedStatus, RoomEntry, Target};
use wusel_net::transport::DynLink;
use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::{Duration, Instant};
use warpzone_core::client::{Event, HostOptions};
use warpzone_protocol::api::{Entry, Spectators, Visibility};

const VERSION: &str = env!("CARGO_PKG_VERSION");

fn login(t: &mut WzTransport) -> Result<()> {
    let base = crate::accounts::wanted_name();
    let deadline = Instant::now() + Duration::from_secs(20);
    let mut attempt = 0u32;
    while Instant::now() < deadline {
        t.poll();
        for e in t.lobby_events.drain(..) {
            match e {
                Event::LoggedIn {
                    account: Some(a), ..
                } => {
                    log::info!("warpzone: logged in as {}", a.username);
                    crate::release::introduce(&mut t.client);
                    return Ok(());
                }
                // (a name that somebody has chosen is theirs as it is, or they choose another)
                Event::LoggedIn { account: None, .. } if !contact::by_launcher() => t.client.register(&crate::accounts::claim()?),
                Event::LoggedIn { account: None, .. } => t.client.register(&base),
                Event::Registered(a) => {
                    log::info!("warpzone: registered as {}", a.username);
                    crate::accounts::is_called(&a);
                    crate::release::introduce(&mut t.client);
                    return Ok(());
                }
                Event::Error { op, message, .. } => {
                    log::warn!("warpzone {op}: {message}");
                    if op.contains("register") {
                        attempt += 1;
                        t.client
                            .register(&format!("{base}{}", std::process::id() % 1000 + attempt));
                    }
                }
                _ => {}
            }
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    // a real fault more often than not (server down, TLS): tell us
    // (we are on a background thread, the player does not wait for it)
    wusel_engine::crash::report(
        "could not log in to Warpzone",
        "login gave up after 20 s (hosting or joining a game)",
    );
    bail!(
        "could not log in to warpzone (server {})",
        warpzone_core::server_url()
    )
}

/// Who may join a game hosted from the menu: the launcher's
/// `WARPZONE_HOST_OPTIONS` (`{"visibility": …}`).
pub fn host_vis_from_launcher() -> Option<HostVis> {
    let v: serde_json::Value = serde_json::from_str(&std::env::var("WARPZONE_HOST_OPTIONS").ok()?).ok()?;
    Some(match v["visibility"].as_str()? {
        "public" => HostVis::Public,
        "friends" => HostVis::Friends,
        _ => HostVis::Private,
    })
}

/// Who may watch a room we host, and how far behind: the launcher's
/// `WARPZONE_HOST_OPTIONS` (`"spectators"`, `"spectator_delay_s"`), else
/// everyone in a public room, friends otherwise; 10 s behind (30 s in a
/// public room, where an opponent might watch along).
fn spectators_for(vis: HostVis) -> (Spectators, u32) {
    let launcher: Option<serde_json::Value> =
        std::env::var("WARPZONE_HOST_OPTIONS").ok().and_then(|v| serde_json::from_str(&v).ok());
    let who = match launcher.as_ref().and_then(|v| v["spectators"].as_str()) {
        Some("nobody") => Spectators::Nobody,
        Some("friends") => Spectators::Friends,
        Some("everyone") => Spectators::Everyone,
        _ if vis == HostVis::Public => Spectators::Everyone,
        _ => Spectators::Friends,
    };
    let delay = launcher
        .as_ref()
        .and_then(|v| v["spectator_delay_s"].as_u64())
        .map_or(if vis == HostVis::Public { 30 } else { 10 }, |d| d.min(3600) as u32);
    (who, delay)
}

/// So many people go into a room of Warpzone (`max_players` of the descriptor says the same); on
/// the local network and by address there is no such number.
const ROOM: usize = 64;

/// The size of a room for so many.
fn room_for(people: usize) -> u32 {
    people.clamp(2, ROOM) as u32
}

/// Open a lobby for `map`: a public room anybody can join from the room
/// list, a friends-only room, or an unlisted room with a join code. A map from a mod carries the
/// active mod set's lockfile.
pub fn host_lobby(map_path: &std::path::Path, vis: HostVis) -> Result<(HostLobby<DynLink>, HostMap)> {
    let map = HostMap::open(map_path)?;
    let mut t = transport()?;
    login(&mut t)?;
    let lockfile = mod_lockfile_for(map_path);
    if let Some(h) = &lockfile {
        log::info!("hosting a mod map: room runs mod set {h}");
    }
    let about = about(&map.title, map.game());
    let me = open_room(&mut t, vis, about, &[map.game()], lockfile, spectators_for(vis));
    let lobby = map.lobby(Box::new(t), &me)?;
    Ok((lobby, map))
}

/// Open a room where people watch a replay together.
pub fn host_show(mut setup: Setup, vis: HostVis) -> Result<HostLobby<DynLink>> {
    let mut t = transport()?;
    login(&mut t)?;
    t.replay = true;
    let mut about = about(&setup.title(), setup.map.game);
    mix(&mut about, &setup.games());
    about.insert(REPLAY.into(), "1".into());
    // (whoever wants to watch just comes in)
    let me = open_room(&mut t, vis, about, &setup.games(), None, (Spectators::Nobody, 0));
    setup.machines.iter_mut().for_each(|m| m.name.clone_from(&me));
    Ok(HostLobby::new(Box::new(t), setup))
}

/// Open a room, for whoever gets its code, in which a closed savegame waits for its people.
pub fn host_closed(mut setup: Setup, games: &[GameId]) -> Result<HostLobby<DynLink>> {
    let mut t = transport()?;
    login(&mut t)?;
    let mut about = about(&setup.title(), setup.map.game);
    mix(&mut about, games);
    let me = open_room(&mut t, HostVis::Private, about, games, None, spectators_for(HostVis::Private));
    setup.machines.iter_mut().for_each(|m| m.name.clone_from(&me));
    Ok(HostLobby::new(Box::new(t), setup))
}

/// In a room's metadata: people watch a replay there.
pub const REPLAY: &str = "replay";
/// … and the rules of the match allow cheats.
pub const CHEATS: &str = "cheats";
/// … the map has no file, it grows from its name (`map` says it: `RD_LSGN5SF0`): so many points wide.
pub const RANDOM: &str = "random";
/// … tribes of several games play: their numbers (as in `game`) with commas.
pub const MIXED: &str = "mixed";

/// This player's name there.
fn open_room(
    t: &mut WzTransport,
    vis: HostVis,
    metadata: BTreeMap<String, String>,
    games: &[GameId],
    lockfile: Option<String>,
    (spectators, spectator_delay_s): (Spectators, u32),
) -> String {
    t.spectator_delay_s = spectator_delay_s;
    crate::release::play(&mut t.client, games);
    // more people than places can come (they share, or the map is repeated)
    t.client.host(HostOptions {
        max_players: room_for(ROOM),
        visibility: match vis {
            HostVis::Public => Visibility::Public,
            HostVis::Friends => Visibility::Friends,
            HostVis::Private | HostVis::Local => Visibility::Unlisted,
        },
        entry: if matches!(vis, HostVis::Private | HostVis::Local) { Entry::Code } else { Entry::Open },
        metadata,
        lockfile,
        spectators,
        spectator_delay_s,
        ..Default::default()
    });
    t.client.account().map(|a| a.username).unwrap_or_else(|| "host".into())
}

/// What the room list shows of a match. (Of one that goes on, the title of the map is not known.)
pub fn about(title: &str, game: GameId) -> BTreeMap<String, String> {
    let mut m = BTreeMap::from([("game".to_string(), (game as u8).to_string())]);
    if let Some(width) = random(title, game) {
        m.insert("map".to_string(), title.to_string());
        m.insert(RANDOM.to_string(), width.to_string());
    } else if !title.is_empty() {
        // (a map without a title of its own has the name of its file)
        m.insert("map".to_string(), title.replace('_', " ").trim().to_string());
    }
    crate::release::tell(&mut m, None);
    m
}

/// How wide the random map with this title is, before it is repeated (`RD_LSGN5SF0 2 × 2`).
fn random(title: &str, game: GameId) -> Option<u16> {
    let ending = match game {
        GameId::S3 => wusel_mapkeys::s3::ENDING,
        GameId::S4 => wusel_mapkeys::s4::ENDING,
        _ => return None,
    };
    let key = title.split(' ').next().filter(|k| k.starts_with("RD_"))?;
    Some(MapKey::from_path(format!("{key}.{ending}").as_ref())?.size())
}

/// Into the metadata of a room we host: which games play there, if there are several.
pub fn mix(metadata: &mut BTreeMap<String, String>, games: &[GameId]) {
    if games.len() > 1 {
        metadata.insert(MIXED.into(), games.iter().map(|g| (*g as u8).to_string()).collect::<Vec<_>>().join(","));
    }
}

/// Whose map a room plays. (Rooms of older versions do not say it.)
pub fn game_of(metadata: &std::collections::BTreeMap<String, String>) -> GameId {
    metadata.get("game").and_then(|g| GameId::from_number(g.parse().ok()?)).unwrap_or_default()
}

/// Who is in a room, the host first, and when their accounts were made (0: the server is older).
fn people(r: &warpzone_protocol::api::RoomInfo) -> Vec<(String, i64)> {
    let others = r.members.iter().chain(&r.local_players).filter(|n| **n != r.host);
    std::iter::once(&r.host).chain(others).map(|n| (n.clone(), r.since.get(n).copied().unwrap_or(0))).collect()
}

fn start_join(target: &Target, t: &mut WzTransport) {
    match target {
        Target::Code(c) => {
            let c = names::normalize_code(c);
            t.client.join_code(&c);
            t.room_code = Some(c);
        }
        Target::Room { id, secret } => {
            t.client.join(id, None, secret.as_deref());
            t.room_id = Some((id.clone(), secret.clone()));
        }
    }
}

/// Join a room's lobby (returns once connected to the host). A room that
/// runs with mods gets its mod set synced (the maps for hosting later; the
/// game itself comes from the host).
pub fn join_lobby(target: &Target, book: Rulebook) -> Result<GuestSession<DynLink>> {
    let mut t = transport()?;
    login(&mut t)?;
    start_join(target, &mut t);
    let code = target.to_string();
    let deadline = Instant::now() + Duration::from_secs(90);
    let (mut host, mut syncing) = (None, false);
    loop {
        if Instant::now() > deadline {
            bail!("timed out joining room {code}");
        }
        for e in t.poll() {
            if let NetEvent::PeerJoined(p) = e {
                host.get_or_insert(p);
            }
        }
        for e in t.lobby_events.drain(..) {
            match e {
                Event::Error { op, message, .. } if op == "mods" => {
                    // the game itself comes from the host: play on
                    log::warn!("mod sync failed: {message}");
                    syncing = false;
                }
                Event::OtherRules { rules, game_version } => return Err(crate::release::refused(&t.client, &rules, &game_version)),
                Event::Error { message, .. } => bail!("warpzone: {message}"),
                Event::RoomJoined { room, .. } => {
                    // (as it is: the engine says what to do)
                    crate::release::check(&room)?;
                    if let Some(h) = &room.lockfile {
                        log::info!("room runs mods {h}: syncing them");
                        t.client.sync_mods(h);
                        syncing = true;
                    }
                }
                Event::ModsSynced { paths, .. } => {
                    log::info!("mods synced: {paths:?}");
                    syncing = false;
                }
                Event::KnockDenied { .. } | Event::Kicked { .. } | Event::RoomClosed { .. } => {
                    bail!("could not join: {e:?}")
                }
                _ => {}
            }
        }
        if let Some(p) = host
            && !syncing
        {
            return Ok(GuestSession::new(Box::new(t) as DynLink, p, VERSION, book));
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// Host `map` in an unlisted room with a join code.
pub fn host(map_path: &std::path::Path) -> Result<(Session, u32)> {
    let map = HostMap::open(map_path)?;
    let game = map.begin_open()?;
    let players = game.players().max(1);
    let mut t = transport()?;
    login(&mut t)?;
    let metadata = about(&map.title, map.game());
    t.spectator_delay_s = std::env::var("WUSEL_SPECTATOR_DELAY").ok().and_then(|d| d.parse().ok()).unwrap_or(10);
    crate::release::play(&mut t.client, &[map.game()]);
    t.client.host(HostOptions {
        max_players: room_for(players.into()),
        visibility: Visibility::Unlisted,
        entry: Entry::Code,
        metadata,
        spectators: Spectators::Everyone,
        spectator_delay_s: t.spectator_delay_s,
        ..Default::default()
    });
    let me = t.client.account();
    let mut host = Host::new(Box::new(t) as DynLink, game, 1, (2..=players).collect());
    if let Some(me) = me {
        host.name = platform::known_as(&me.username);
        host.identity = Some(me.id.to_string());
    }
    host.texture_set = map.texture_set();
    Ok((Session::Host(Box::new(host)), u32::from(map.texture_set())))
}

/// Join a room by its code and wait for the game state.
pub fn join(code: &str, book: Rulebook) -> Result<(Session, u32)> {
    let mut t = transport()?;
    login(&mut t)?;
    t.client.join_code(code);
    t.room_code = Some(code.to_string());
    let deadline = Instant::now() + Duration::from_secs(60);
    let host = loop {
        if Instant::now() > deadline {
            bail!("timed out joining room {code}");
        }
        let evs = t.poll();
        for e in t.lobby_events.drain(..) {
            match e {
                Event::OtherRules { rules, game_version } => return Err(crate::release::refused(&t.client, &rules, &game_version)),
                Event::Error { message, .. } => bail!("warpzone: {message}"),
                Event::RoomJoined { room, .. } => {
                    crate::release::check(&room)?;
                    log::info!("joined room {code}, connecting to the host…")
                }
                Event::KnockDenied { .. } | Event::Kicked { .. } | Event::RoomClosed { .. } => {
                    bail!("could not join: {e:?}")
                }
                _ => {}
            }
        }
        if let Some(p) = evs.iter().find_map(|e| {
            if let NetEvent::PeerJoined(p) = e {
                Some(*p)
            } else {
                None
            }
        }) {
            break p;
        }
        std::thread::sleep(Duration::from_millis(10));
    };
    let mut g = GuestSession::new(Box::new(t) as DynLink, host, VERSION, book);
    g.set_ring(wusel_engine::keyring::ring());
    let mut deadline = deadline;
    while g.game.is_none() {
        if Instant::now() > deadline {
            bail!("timed out waiting for the game state");
        }
        g.poll();
        // (a host that is still opening the match says so)
        if g.host_loads() {
            deadline = Instant::now() + Duration::from_secs(60);
        }
        wusel_engine::online::fit_rules(&mut g);
        if let Some(other) = &g.other {
            return Err(anyhow::Error::new(other.clone()));
        }
        if let Some(r) = &g.kicked {
            bail!("kicked: {r}");
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    log::info!("joined as player {}", g.player);
    let texture_set = g.texture_set as u32;
    Ok((Session::Guest(Box::new(g)), texture_set))
}

/// Host a saved network game again (`saves/network`): the players get their seats
/// back when they join with the new room code; it starts paused.
pub fn host_resume(path: &std::path::Path, book: Rulebook) -> Result<(Session, u32)> {
    let (saved, roster) = wusel_engine::savegame::load_network(path, book)?;
    saved.begins();
    let texture_set = saved.texture_set;
    let mut t = transport()?;
    login(&mut t)?;
    let seats = roster.seats.len() + roster.free.len() + 1;
    let (spectators, spectator_delay_s) = spectators_for(HostVis::Private);
    t.spectator_delay_s = spectator_delay_s;
    let games = saved.game.games();
    crate::release::play(&mut t.client, &games);
    let mut metadata = about("", games[0]);
    mix(&mut metadata, &games);
    t.client.host(HostOptions {
        max_players: room_for(seats),
        visibility: Visibility::Unlisted,
        entry: Entry::Code,
        metadata,
        spectators,
        spectator_delay_s,
        ..Default::default()
    });
    let me = t.client.account();
    let id = me.as_ref().map(|a| a.id.to_string());
    let mut host = Host::resume(Box::new(t) as DynLink, saved.game, &roster, id.as_deref());
    host.game.set_crew(saved.crew);
    if saved.desk.again {
        host.set_options(wusel_engine::options::session_rules_again(&host.game));
    }
    if let Some(me) = me {
        host.name = platform::known_as(&me.username);
    }
    host.set_ring(wusel_engine::keyring::ring());
    log::info!(
        "resuming {} as player {} (paused until everybody is back, or P)",
        path.display(),
        host.player
    );
    Ok((Session::Host(Box::new(host)), texture_set))
}

/// Watch a running game as a spectator: join the room as one and wait for
/// the host's stream to bring the game.
pub fn spectate(target: &Target) -> Result<(Session, u32)> {
    let mut t = transport()?;
    login(&mut t)?;
    match target {
        Target::Code(c) => t.client.join_code_spectator(c),
        Target::Room { id, secret } => t.client.join_spectator(id, None, secret.as_deref()),
    }
    let deadline = Instant::now() + Duration::from_secs(30);
    let map = loop {
        anyhow::ensure!(Instant::now() < deadline, "timed out joining room {target} as a spectator");
        t.client.poll();
        let mut joined = None;
        while let Some(e) = t.client.next_event() {
            match e {
                Event::RoomJoined { room, .. } => {
                    crate::release::check(&room)?;
                    joined = Some(room.metadata.get("map").cloned().unwrap_or_default());
                }
                Event::OtherRules { rules, game_version } => return Err(crate::release::refused(&t.client, &rules, &game_version)),
                Event::Error { message, .. } => bail!("warpzone: {message}"),
                Event::Kicked { .. } | Event::RoomClosed { .. } => bail!("could not watch: the game is over"),
                _ => {}
            }
        }
        if let Some(m) = joined {
            break m;
        }
        std::thread::sleep(Duration::from_millis(10));
    };
    log::info!("watching room {target} ({map})");
    // the stream starts at a keyframe up to two minutes old, plus the delay;
    // a big map's keyframe takes a while at the feed's rate
    crate::replay_kit::live_viewer(t, map, Duration::from_secs(150))
}

// ------------------------------------------------------------------ mods

/// Mods are maps: the active mod set (chosen in the launcher's Mods tab, or
/// synced from a room) as installed by Warpzone, unpacked.
fn mod_store() -> warpzone_core::modstore::ModStore {
    warpzone_core::modstore::ModStore::new(crate::wz::GAME_ID, true)
}

/// The maps of the active mod set: (mod title, map file).
pub fn mod_maps() -> Vec<(String, std::path::PathBuf)> {
    let store = mod_store();
    let Some(lock) = store.active() else {
        return Vec::new();
    };
    let Ok(paths) = store.paths(&lock) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for (name, dir) in lock.order.iter().zip(paths) {
        let mut stack = vec![dir];
        while let Some(d) = stack.pop() {
            if d.is_file() {
                if d.extension().is_some_and(|e| e.eq_ignore_ascii_case("map")) {
                    out.push((name.clone(), d));
                }
                continue;
            }
            for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
                stack.push(e.path());
            }
        }
    }
    out.sort();
    out
}

/// The lockfile hash a room hosted on `map` carries: the active mod set's
/// when the map comes from a mod.
fn mod_lockfile_for(map: &std::path::Path) -> Option<String> {
    let store = mod_store();
    if !map.starts_with(&store.root) {
        return None;
    }
    store.active().map(|l| l.hash)
}

// ------------------------------------------------------------ room list

/// The room list and the friends (friends.rs), refreshed every few seconds
/// on a background thread while the join or friends screen is open
/// (dropping the browser stops the thread). While it runs, friends see us
/// playing.
pub fn browser() -> Browser {
        let (tx, rx) = std::sync::mpsc::channel();
        let (ops, ops_rx) = std::sync::mpsc::channel::<wusel_engine::online::friends::Op>();
        let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let st = stop.clone();
        let _ = std::thread::Builder::new()
            .name("wz-rooms".into())
            .spawn(move || {
                let stopped = || st.load(std::sync::atomic::Ordering::Relaxed);
                let mut t = match transport() {
                    Ok(t) => t,
                    Err(e) => {
                        let _ = tx.send(BrowserMsg::Rooms(Err(format!("{e:#}"))));
                        return;
                    }
                };
                if let Err(e) = login(&mut t) {
                    let _ = tx.send(BrowserMsg::Rooms(Err(format!("{e:#}"))));
                    return;
                }
                t.client.set_presence(Some(crate::wz::GAME_ID));
                let api = t.client.api();
                let code = api.friend_code().ok().map(|c| c.code);
                let mut raw: Vec<warpzone_protocol::api::RoomInfo> = Vec::new();
                let mut friend_list = None;
                let mut last: Option<Instant> = None;
                while !stopped() {
                    if last.is_none_or(|l| l.elapsed() > Duration::from_secs(4)) {
                        last = Some(Instant::now());
                        t.client.list_rooms(false);
                        t.client.request_friends();
                    }
                    while let Ok(op) = ops_rx.try_recv() {
                        let note = crate::friends::run(&api, &op);
                        if tx.send(BrowserMsg::Note(note)).is_err() {
                            return;
                        }
                        t.client.request_friends();
                    }
                    t.poll();
                    let mut changed = false;
                    for e in t.lobby_events.drain(..) {
                        match e {
                            Event::RoomList(rooms) => {
                                crate::release::look_at(&api, &rooms);
                                let list = rooms
                                    .iter()
                                    .filter(|r| {
                                        matches!(r.visibility, Visibility::Public | Visibility::Friends)
                                            && r.entry != Entry::Code
                                            && !r.metadata.contains_key("s4-continue")
                                    })
                                    .map(|r| RoomEntry {
                                        map: r.metadata.get("map").cloned().unwrap_or_default(),
                                        game: game_of(&r.metadata),
                                        id: r.id.clone(),
                                        name: r.name.clone(),
                                        players: r.players,
                                        max_players: r.max_players,
                                        version: r.game_version.clone(),
                                        release: Some(crate::release::of_room(r)),
                                        modded: r.lockfile.is_some(),
                                        language: r.audience.languages.first().cloned(),
                                        friends: r.visibility == Visibility::Friends,
                                        lan: false,
                                        watchable: r.spectators != Spectators::Nobody,
                                        replay: r.metadata.contains_key(REPLAY),
                                        cheats: r.metadata.contains_key(CHEATS),
                                        people: people(r),
                                    })
                                    .collect();
                                raw = rooms;
                                changed = true;
                                if tx.send(BrowserMsg::Rooms(Ok(list))).is_err() {
                                    return;
                                }
                            }
                            Event::Friends(list) => {
                                friend_list = Some(list);
                                changed = true;
                            }
                            Event::FriendRequest { .. }
                            | Event::FriendAccepted { .. }
                            | Event::FriendPresence { .. } => t.client.request_friends(),
                            _ => {}
                        }
                    }
                    if changed && let Some(l) = &friend_list {
                        let v = crate::friends::view(l, &raw, code.clone(), crate::wz::GAME_ID);
                        if tx.send(BrowserMsg::Friends(v)).is_err() {
                            return;
                        }
                    }
                    std::thread::sleep(Duration::from_millis(50));
                }
            });
        Browser::new(rx, Some(ops), stop)
}

// --------------------------------------------------------------- ranked

/// The ranked queue (descriptor `[[ladder]]`): two players, one map from
/// the pool, no lobby.
pub const RANKED_QUEUE: &str = "1v1";

/// Two-player maps of the install's multiplayer folder (the ranked pool).
pub fn ranked_maps() -> Vec<std::path::PathBuf> {
    let Some(data) = wusel_formats::install::find() else {
        return Vec::new();
    };
    let dir = data.join("Map/Multiplayer");
    let mut maps: Vec<_> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("map")))
        .filter(|p| {
            wusel_game::randmap::open_map(p)
                .ok()
                .and_then(|m| m.players().ok().map(|p| p.len()))
                == Some(2)
        })
        .collect();
    maps.sort();
    maps
}

/// Queue for a ranked match, wait for it and start the game. `cancel`
/// leaves the queue; `status` gets progress for the menu.
pub fn ranked(
    book: Rulebook,
    cancel: Arc<std::sync::atomic::AtomicBool>,
    status: std::sync::mpsc::Sender<RankedStatus>,
) -> Result<(Session, u32)> {
    let mut t = transport()?;
    login(&mut t)?;
    let me = t.client.account().context("no Warpzone account")?;
    crate::release::play(&mut t.client, &[GameId::S4]);
    t.client.queue(RANKED_QUEUE, "stock");
    let cancelled = || cancel.load(std::sync::atomic::Ordering::Relaxed);
    // 1. the match
    let (match_id, hosting) = loop {
        if cancelled() {
            t.client.leave_queue();
            std::thread::sleep(Duration::from_millis(300));
            bail!("left the ranked queue");
        }
        let _ = t.poll();
        let mut found = None;
        for e in t.lobby_events.drain(..) {
            match e {
                Event::Queued(q) => {
                    let _ = status.send(RankedStatus::Waiting(q.waiting));
                }
                Event::MatchFound {
                    match_id, host, teams, ..
                } => {
                    log::info!("ranked match {match_id}: {teams:?} (hosting: {host})");
                    found = Some((match_id, host));
                }
                Event::Error { op, message, .. } if op.contains("queue") => {
                    bail!("ranked queue: {message}")
                }
                _ => {}
            }
        }
        if let Some(f) = found {
            break f;
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    let _ = status.send(RankedStatus::Found);
    t.ranked = Some(crate::wz::Ranked {
        match_id: match_id.clone(),
        queue: RANKED_QUEUE.into(),
        me: me.id,
        others: Vec::new(),
    });
    let deadline = Instant::now() + Duration::from_secs(90);
    if hosting {
        // 2a. the strongest player hosts: map from the pool by match id
        let pool = ranked_maps();
        anyhow::ensure!(!pool.is_empty(), "no two-player maps for ranked play");
        let pick = match_id
            .bytes()
            .fold(0u32, |h, b| h.wrapping_mul(31).wrapping_add(b as u32));
        let map_path = &pool[pick as usize % pool.len()];
        let map = HostMap::open(map_path)?;
        let mut lobby = map.lobby(Box::new(t), &platform::known_as(&me.username))?;
        // chance has made this player the host: rated matches have the original numbers
        lobby.setup.changes.clear();
        // … and nothing that lies beside the map on this machine, nor what that would have changed
        lobby.setup.set_script(None);
        lobby.setup.set_options(wusel_engine::options::rules(map.game().rules()));
        // (as long as a ladder does not name its rules: our own)
        lobby.wants = crate::release::word(&[map.game()]);
        lobby.set_ring(wusel_engine::keyring::ring());
        loop {
            anyhow::ensure!(Instant::now() < deadline, "the opponent did not arrive");
            anyhow::ensure!(!cancelled(), "left the ranked match");
            lobby.poll(|t, p| t.peer_name(p));
            wz_of(&mut lobby.transport).lobby_events.clear();
            if lobby.setup.players().len() >= 2 {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        wz_of(&mut lobby.transport).client.set_metadata(about(&map.title, map.game()));
        wz_of(&mut lobby.transport).client.set_closed(true);
        let loading = lobby.load();
        let game = map.begin(&lobby.setup);
        lobby.loaded(loading);
        let mut game = game?;
        game.agree_on_cheats(false);
        let texture_set = map.texture_set();
        let mut host = lobby.start(game, texture_set);
        host.set_options(wusel_engine::options::session_rules(&host.game));
        host.name = platform::known_as(&me.username);
        host.identity = Some(me.id.to_string());
        log::info!("ranked match on {}", map_path.display());
        Ok((Session::Host(Box::new(host)), texture_set as u32))
    } else {
        // 2b. guest: the library joins the match room; wait for the host
        let host = loop {
            anyhow::ensure!(Instant::now() < deadline, "the ranked match did not open");
            anyhow::ensure!(!cancelled(), "left the ranked match");
            let evs = t.poll();
            if let Some(p) = evs.iter().find_map(|e| match e {
                NetEvent::PeerJoined(p) => Some(*p),
                _ => None,
            }) {
                break p;
            }
            for e in t.lobby_events.drain(..) {
                match e {
                    Event::OtherRules { rules, game_version } => return Err(crate::release::refused(&t.client, &rules, &game_version)),
                    Event::Error { op, message, .. } if op == "join" => {
                        bail!("joining the ranked match: {message}")
                    }
                    Event::RoomClosed { .. } | Event::Kicked { .. } => {
                        bail!("the ranked match was closed")
                    }
                    _ => {}
                }
            }
            std::thread::sleep(Duration::from_millis(10));
        };
        let mut g = GuestSession::new(Box::new(t) as DynLink, host, VERSION, book);
        g.set_ring(wusel_engine::keyring::ring());
        let mut deadline = deadline;
        while g.game.is_none() {
            anyhow::ensure!(Instant::now() < deadline, "timed out waiting for the game");
            anyhow::ensure!(g.kicked.is_none(), "the host closed the match");
            g.poll();
            if g.host_loads() {
                deadline = Instant::now() + Duration::from_secs(90);
            }
            wusel_engine::online::fit_rules(&mut g);
            std::thread::sleep(Duration::from_millis(10));
        }
        let ts = g.texture_set as u32;
        Ok((Session::Guest(Box::new(g)), ts))
    }
}

/// A Warpzone connection as the account this machine plays with
/// (accounts::current: the launcher's, the set-up's account row, primary).
pub(crate) fn transport() -> anyhow::Result<WzTransport> {
    // (the pages do not come here then; whatever else does ends here)
    anyhow::ensure!(contact::allowed(), "{}", tr!("online-is-off"));
    crate::wz::set_account(Some(crate::accounts::current()));
    WzTransport::new(VERSION)
}

/// The Warpzone transport behind a session's link.
pub fn wz_of(link: &mut DynLink) -> &mut WzTransport {
    link.as_any_mut().downcast_mut::<WzTransport>().expect("a Warpzone link")
}

/// What there is to play with others. The Vanilla preset only goes without what the accounts add:
/// matches are opened, listed and joined as ever. A launcher that asks for the original game wants
/// none of that to be seen.
fn caps(launcher: bool, vanilla: bool) -> Caps {
    let full = !launcher && !vanilla;
    Caps { visibility: !launcher, friends: full, ranked: full, spectate: true, address: false, code: true }
}

/// Multiplayer over Warpzone, as the engine's `Online`.
pub struct WarpzoneOnline;

impl Online for WarpzoneOnline {
    fn caps(&self) -> Caps {
        caps(crate::warp::vanilla(), wusel_engine::vanilla())
    }
    /// (without a name nobody can be there: whoever has to choose another one is asked again)
    fn opened(&self) -> bool {
        contact::opened() && crate::accounts::asks_name().is_none()
    }
    fn about(&self) -> String {
        crate::accounts::asks_again()
    }
    fn asks_name(&self) -> Option<String> {
        crate::accounts::asks_name()
    }
    fn open(&self, name: &str) -> Result<()> {
        contact::open(name)
    }
    fn knows(&self, target: &Target) -> bool {
        match target {
            Target::Code(c) => names::is_code(&names::normalize_code(c), names::ROOM_CODE_LEN),
            // (as the local network has them: an address)
            Target::Room { id, .. } => id.parse::<std::net::SocketAddr>().is_err(),
        }
    }
    /// (the number of an account)
    fn knows_player(&self, identity: &str) -> bool {
        identity.parse::<i64>().is_ok() && identity.len() < 16
    }
    fn host_lobby(&self, map: &std::path::Path, vis: HostVis) -> Result<(HostLobby<DynLink>, HostMap)> {
        host_lobby(map, vis)
    }
    fn host_show(&self, setup: Setup, vis: HostVis) -> Result<HostLobby<DynLink>> {
        host_show(setup, vis)
    }
    fn host_closed(&self, _path: &std::path::Path, setup: Setup, games: &[GameId]) -> Result<HostLobby<DynLink>> {
        host_closed(setup, games)
    }
    fn join_lobby(&self, target: &Target, book: Rulebook) -> Result<GuestSession<DynLink>> {
        join_lobby(target, book)
    }
    fn host(&self, map: &std::path::Path) -> Result<(Session, u32)> {
        host(map)
    }
    fn join(&self, code: &str, book: Rulebook) -> Result<(Session, u32)> {
        join(&names::normalize_code(code), book)
    }
    fn host_resume(&self, path: &std::path::Path, book: Rulebook) -> Result<(Session, u32)> {
        host_resume(path, book)
    }
    fn spectate(&self, target: &Target) -> Result<(Session, u32)> {
        spectate(target)
    }
    fn browser(&self) -> Browser {
        browser()
    }
    fn ranked(&self, book: Rulebook, cancel: Arc<std::sync::atomic::AtomicBool>, status: std::sync::mpsc::Sender<RankedStatus>) -> Result<(Session, u32)> {
        ranked(book, cancel, status)
    }
    fn mod_maps(&self) -> Vec<(String, std::path::PathBuf)> {
        mod_maps()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The website and other lists show it as it stands there.
    #[test]
    fn a_room_says_its_map_in_words() {
        let of = |title: &str, game| {
            let m = about(title, game);
            (m.get("map").cloned().unwrap_or_default(), m.get(RANDOM).cloned())
        };
        let words = |s: &str| (s.to_string(), None);
        assert_eq!(of("Aztec", GameId::S3), words("Aztec"));
        assert_eq!(of("Vier_Inseln_2 2 × 2", GameId::S4), words("Vier Inseln 2 2 × 2"));
        assert_eq!(of("", GameId::S4), words(""));
        // a random one keeps the name it grows from, whatever language the reader has
        let key = "LSGN5SF0".parse::<wusel_mapkeys::Key>().unwrap();
        let (name, width) = (MapKey::S4(key).title(), Some(key.size.to_string()));
        assert_eq!(of(&name, GameId::S4), (name.clone(), width.clone()));
        assert_eq!(of(&format!("{name} 2 × 2"), GameId::S4), (format!("{name} 2 × 2"), width));
        // … but only in its own game, and only if it is one
        assert_eq!(of(&name, GameId::S2).1, None);
        assert_eq!(of("RD_nothing", GameId::S4), words("RD nothing"));
    }

    #[test]
    fn a_room_says_when_games_are_mixed() {
        let of = |games: &[GameId]| {
            let mut m = about("Aztec", GameId::S3);
            mix(&mut m, games);
            assert!(m.iter().map(|(k, v)| k.len() + v.len()).sum::<usize>() < 420, "{m:?}");
            m.get(MIXED).cloned()
        };
        assert_eq!(of(&[GameId::S3]), None);
        assert_eq!(of(&[GameId::S2, GameId::S4]).as_deref(), Some("2,0"));
    }

    /// Whoever plays as in the original has others to play with: only what accounts add is missing.
    #[test]
    fn matches_are_there_without_friends_and_ladder() {
        let of = |launcher, vanilla| {
            let c = super::caps(launcher, vanilla);
            ([c.visibility, c.friends, c.ranked], c.spectate, c.address)
        };
        assert_eq!(of(false, false), ([true; 3], true, false));
        assert_eq!(of(false, true), ([true, false, false], true, false));
        // (a launcher that wants the original shows nothing of the service, but a code still counts)
        assert_eq!(of(true, true), ([false; 3], true, false));
    }
}

//! Multiplayer over Warpzone (`WarpzoneOnline`, the engine's `Online`):
//! rooms, the room list, friends, ranked matches, spectators, mods. Setup
//! blocks (the menu runs it on a background thread). The server comes from
//! WARPZONE_SERVER, the player name from WUSEL_NAME.

use wusel_engine::session::Session;
use anyhow::{Context, Result, bail};
use wusel_formats::map::MapFile;
use wusel_game::game::Game;
use wusel_game::rules::Rules;
use wusel_net::lockstep::{GuestSession, Host};
use wusel_net::transport::{NetEvent, Transport};
use crate::wz::WzTransport;
use wusel_engine::online::{Browser, BrowserMsg, Caps, HostVis, Online, RankedStatus, RoomEntry, Target};
use wusel_net::transport::DynLink;
use std::sync::Arc;
use std::time::{Duration, Instant};
use warpzone_core::client::{Event, HostOptions};
use warpzone_protocol::api::{Entry, Spectators, Visibility};

const VERSION: &str = env!("CARGO_PKG_VERSION");

fn login(t: &mut WzTransport) -> Result<()> {
    let base = std::env::var("WUSEL_NAME").unwrap_or_else(|_| "settler".into());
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
                    return Ok(());
                }
                Event::LoggedIn { account: None, .. } => t.client.register(&base),
                Event::Registered(a) => {
                    log::info!("warpzone: registered as {}", a.username);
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

/// Open a lobby for `map`: a public room anybody can join from the room
/// list, a friends-only room, or an unlisted room with a join code. A map from a mod carries the
/// active mod set's lockfile.
pub fn host_lobby(
    map_path: &std::path::Path,
    vis: HostVis,
) -> Result<(wusel_net::lobby::HostLobby<DynLink>, MapFile, u8)> {
    let map = wusel_game::randmap::open_map(map_path).with_context(|| format!("loading {}", map_path.display()))?;
    let texture_set = if map.general()?.mcd2_textures() {
        41
    } else {
        2
    };
    let players = map.players()?.len().max(1) as u32;
    let mut t = transport()?;
    login(&mut t)?;
    let name = map_path
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let mut metadata = std::collections::BTreeMap::new();
    metadata.insert("map".to_string(), name.clone());
    let lockfile = mod_lockfile_for(map_path);
    if let Some(h) = &lockfile {
        log::info!("hosting a mod map: room runs mod set {h}");
    }
    let (spectators, spectator_delay_s) = spectators_for(vis);
    t.spectator_delay_s = spectator_delay_s;
    // archon mode / co-op campaign: more players than seats (they share);
    // the original's limit of 8 online players
    let _ = players;
    t.client.host(HostOptions {
        max_players: 8,
        visibility: match vis {
            HostVis::Public => Visibility::Public,
            HostVis::Friends => Visibility::Friends,
            HostVis::Private => Visibility::Unlisted,
        },
        entry: if vis == HostVis::Private { Entry::Code } else { Entry::Open },
        metadata,
        lockfile,
        spectators,
        spectator_delay_s,
        ..Default::default()
    });
    let me = t
        .client
        .account()
        .map(|a| a.username)
        .unwrap_or_else(|| "host".into());
    let mut lobby = wusel_net::lobby::HostLobby::new(Box::new(t) as DynLink, &map, &name, &me)?;
    if wusel_net::lobby::HostLobby::<DynLink>::is_campaign_map(map_path) {
        // co-op campaign: everybody plays the player's tribe
        lobby.set_campaign(&map, map_path);
    }
    Ok((lobby, map, texture_set))
}

fn start_join(target: &Target, t: &mut WzTransport) {
    match target {
        Target::Code(c) => {
            let c = c.to_ascii_uppercase();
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
pub fn join_lobby(target: &Target, rules: Arc<Rules>) -> Result<GuestSession<DynLink>> {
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
                Event::Error { message, .. } => bail!("warpzone: {message}"),
                Event::RoomJoined { room, .. } => {
                    if room.game_version != VERSION {
                        bail!(
                            "this game runs Wusel Engine {} (you have {VERSION})",
                            room.game_version
                        );
                    }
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
            return Ok(GuestSession::new(Box::new(t) as DynLink, p, VERSION, rules));
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// Host `map` in an unlisted room with a join code.
pub fn host(map_path: &std::path::Path, rules: Arc<Rules>) -> Result<(Session, u32)> {
    let map = wusel_game::randmap::open_map(map_path).with_context(|| format!("loading {}", map_path.display()))?;
    let texture_set = if map.general()?.mcd2_textures() {
        41
    } else {
        2
    };
    let players = map.players()?.len().max(1) as u8;
    let mut game = Game::from_map(&map, rules)?;
    game.tweaks = wusel_engine::options::tweaks();
    // WUSEL_AI_SEATS="3:2,4:1": computer players (seat:level), for testing
    for seat in std::env::var("WUSEL_AI_SEATS").unwrap_or_default().split(',') {
        if let Some((p, l)) = seat.split_once(':') {
            if let (Ok(p), Ok(l)) = (p.trim().parse(), l.trim().parse()) {
                game.set_ai(p, l);
            }
        }
    }
    let mut t = transport()?;
    login(&mut t)?;
    let name = map_path
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let mut metadata = std::collections::BTreeMap::new();
    metadata.insert("map".to_string(), name);
    t.spectator_delay_s = std::env::var("WUSEL_SPECTATOR_DELAY").ok().and_then(|d| d.parse().ok()).unwrap_or(10);
    t.client.host(HostOptions {
        max_players: players as u32,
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
        host.name = me.username;
        host.identity = Some(me.id.to_string());
    }
    host.texture_set = texture_set as u8;
    Ok((Session::Host(Box::new(host)), texture_set))
}

/// Join a room by its code and wait for the game state.
pub fn join(code: &str, rules: Arc<Rules>) -> Result<(Session, u32)> {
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
        if let Some(p) = evs.iter().find_map(|e| {
            if let NetEvent::PeerJoined(p) = e {
                Some(*p)
            } else {
                None
            }
        }) {
            break p;
        }
        for e in t.lobby_events.drain(..) {
            match e {
                Event::Error { message, .. } => bail!("warpzone: {message}"),
                Event::RoomJoined { .. } => {
                    log::info!("joined room {code}, connecting to the host…")
                }
                Event::KnockDenied { .. } | Event::Kicked { .. } | Event::RoomClosed { .. } => {
                    bail!("could not join: {e:?}")
                }
                _ => {}
            }
        }
        std::thread::sleep(Duration::from_millis(10));
    };
    let mut g = GuestSession::new(Box::new(t) as DynLink, host, VERSION, rules);
    while g.game.is_none() {
        if Instant::now() > deadline {
            bail!("timed out waiting for the game state");
        }
        g.poll();
        if let Some(r) = &g.kicked {
            bail!("kicked: {r}");
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    log::info!("joined as player {}", g.player);
    let texture_set = g.texture_set as u32;
    Ok((Session::Guest(Box::new(g)), texture_set))
}

/// Host a saved network game again (`.s4mp`): the players get their seats
/// back when they join with the new room code; it starts paused.
pub fn host_resume(path: &std::path::Path, rules: Arc<Rules>) -> Result<(Session, u32)> {
    let (game, texture_set, roster) = wusel_engine::savegame::load_network(path, rules)?;
    let mut t = transport()?;
    login(&mut t)?;
    let seats = (roster.seats.len() + roster.free.len() + 1) as u32;
    let (spectators, spectator_delay_s) = spectators_for(HostVis::Private);
    t.spectator_delay_s = spectator_delay_s;
    t.client.host(HostOptions {
        max_players: seats.max(2),
        visibility: Visibility::Unlisted,
        entry: Entry::Code,
        spectators,
        spectator_delay_s,
        ..Default::default()
    });
    let me = t.client.account();
    let id = me.as_ref().map(|a| a.id.to_string());
    let mut host = Host::resume(Box::new(t) as DynLink, game, &roster, id.as_deref());
    if let Some(me) = me {
        host.name = me.username;
    }
    log::info!(
        "resuming {} as player {} (paused until everybody is back, or P)",
        path.display(),
        host.player
    );
    Ok((Session::Host(Box::new(host)), texture_set))
}

/// Play on from a replay online: host `game` in a code room; `open` are
/// the seats for the players who join with the code. It starts paused and
/// runs once they are all in.
pub fn host_replay(r: wusel_engine::replay::Resumed) -> Result<(Session, u32)> {
    let mut t = transport()?;
    login(&mut t)?;
    let (spectators, spectator_delay_s) = spectators_for(HostVis::Private);
    t.spectator_delay_s = spectator_delay_s;
    t.client.host(HostOptions {
        max_players: (r.open.len() as u32 + 1).max(2),
        visibility: Visibility::Unlisted,
        entry: Entry::Code,
        spectators,
        spectator_delay_s,
        ..Default::default()
    });
    let me = t.client.account();
    let mut host = Host::from_replay(Box::new(t) as DynLink, r.game, r.me, r.open, r.texture_set as u8);
    if let Some(me) = me {
        host.name = me.username;
        host.identity = Some(me.id.to_string());
    }
    log::info!("playing on from a replay as player {}: waiting for the others", r.me);
    Ok((Session::Host(Box::new(host)), r.texture_set))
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
                    if room.game_version != VERSION {
                        bail!("this game runs Wusel Engine {} (you have {VERSION})", room.game_version);
                    }
                    joined = Some(room.metadata.get("map").cloned().unwrap_or_default());
                }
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
                                let list = rooms
                                    .iter()
                                    .filter(|r| {
                                        matches!(r.visibility, Visibility::Public | Visibility::Friends)
                                            && r.entry != Entry::Code
                                            && !r.metadata.contains_key("s4-continue")
                                    })
                                    .map(|r| RoomEntry {
                                        map: r.metadata.get("map").cloned().unwrap_or_default(),
                                        id: r.id.clone(),
                                        name: r.name.clone(),
                                        players: r.players,
                                        max_players: r.max_players,
                                        version: r.game_version.clone(),
                                        modded: r.lockfile.is_some(),
                                        language: r.audience.languages.first().cloned(),
                                        friends: r.visibility == Visibility::Friends,
                                        watchable: r.spectators != Spectators::Nobody,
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
    rules: Arc<Rules>,
    cancel: Arc<std::sync::atomic::AtomicBool>,
    status: std::sync::mpsc::Sender<RankedStatus>,
) -> Result<(Session, u32)> {
    let mut t = transport()?;
    login(&mut t)?;
    let me = t.client.account().context("no Warpzone account")?;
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
        let map = wusel_game::randmap::open_map(map_path)?;
        let texture_set: u8 = if map.general()?.mcd2_textures() { 41 } else { 2 };
        let name = map_path
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        let mut lobby = wusel_net::lobby::HostLobby::new(Box::new(t) as DynLink, &map, &name, &me.username)?;
        loop {
            anyhow::ensure!(Instant::now() < deadline, "the opponent did not arrive");
            anyhow::ensure!(!cancelled(), "left the ranked match");
            lobby.poll(|t, p| t.peer_name(p));
            wz_of(&mut lobby.transport).lobby_events.clear();
            if lobby.state.slots.iter().filter(|s| !s.name.is_empty()).count() >= 2 {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        let mut meta = std::collections::BTreeMap::new();
        meta.insert("map".to_string(), name);
        wz_of(&mut lobby.transport).client.set_metadata(meta);
        wz_of(&mut lobby.transport).client.set_closed(true);
        lobby.tweaks = wusel_engine::options::tweaks();
        let mut host = lobby.start(&map, rules, texture_set)?;
        host.set_options(wusel_engine::options::session_rules());
        host.name = me.username;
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
        let mut g = GuestSession::new(Box::new(t) as DynLink, host, VERSION, rules);
        while g.game.is_none() {
            anyhow::ensure!(Instant::now() < deadline, "timed out waiting for the game");
            anyhow::ensure!(g.kicked.is_none(), "the host closed the match");
            g.poll();
            std::thread::sleep(Duration::from_millis(10));
        }
        let ts = g.texture_set as u32;
        Ok((Session::Guest(Box::new(g)), ts))
    }
}

/// A Warpzone connection as the account this machine plays with
/// (accounts::current: the launcher's, the set-up's account row, primary).
fn transport() -> anyhow::Result<WzTransport> {
    crate::wz::set_account(Some(crate::accounts::current()));
    WzTransport::new(VERSION)
}

/// The Warpzone transport behind a session's link.
pub fn wz_of(link: &mut DynLink) -> &mut WzTransport {
    link.as_any_mut().downcast_mut::<WzTransport>().expect("a Warpzone link")
}

/// Multiplayer over Warpzone, as the engine's `Online`.
pub struct WarpzoneOnline;

impl Online for WarpzoneOnline {
    fn caps(&self) -> Caps {
        let full = !wusel_engine::vanilla();
        Caps { visibility: full, friends: full, ranked: full, spectate: true, address: false }
    }
    fn host_lobby(&self, map: &std::path::Path, vis: HostVis) -> Result<(wusel_net::lobby::HostLobby<DynLink>, MapFile, u8)> {
        host_lobby(map, vis)
    }
    fn join_lobby(&self, target: &Target, rules: Arc<Rules>) -> Result<GuestSession<DynLink>> {
        join_lobby(target, rules)
    }
    fn host(&self, map: &std::path::Path, rules: Arc<Rules>) -> Result<(Session, u32)> {
        host(map, rules)
    }
    fn join(&self, code: &str, rules: Arc<Rules>) -> Result<(Session, u32)> {
        join(&code.to_ascii_uppercase(), rules)
    }
    fn host_resume(&self, path: &std::path::Path, rules: Arc<Rules>) -> Result<(Session, u32)> {
        host_resume(path, rules)
    }
    fn host_replay(&self, r: wusel_engine::replay::Resumed) -> Result<(Session, u32)> {
        host_replay(r)
    }
    fn spectate(&self, target: &Target) -> Result<(Session, u32)> {
        spectate(target)
    }
    fn browser(&self) -> Browser {
        browser()
    }
    fn ranked(&self, rules: Arc<Rules>, cancel: Arc<std::sync::atomic::AtomicBool>, status: std::sync::mpsc::Sender<RankedStatus>) -> Result<(Session, u32)> {
        ranked(rules, cancel, status)
    }
    fn mod_maps(&self) -> Vec<(String, std::path::PathBuf)> {
        mod_maps()
    }
}

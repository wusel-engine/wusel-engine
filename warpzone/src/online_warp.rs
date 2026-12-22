//! Switching games from warp mode, offline and online (kit.md "Warp mode,
//! the warp menu, switching games" and "Seamless switching").
//!
//! **A** (this game is left): the warp menu's Switch game starts the
//! target in standby through libwarpzone (`wzlib::Out`) and plays on until
//! it is ready; then the target takes over, the engine hides, saves and exits.
//! Online the host coordinates the room's machines over the warp channel
//! (255): `prepare` → every guest starts its own target → the host's target
//! hosts the new room → `room` → the guests' targets join it → `ready` →
//! `go`. A target that cannot start in standby is switched to the classic
//! way (hand-off file, `wz_warp_switch` / kit `switch_to`).
//!
//! **B** (the engine is switched to): started in standby, the window hidden,
//! silent, no input; it loads the warp game (or hosts / joins the online
//! one), says ready and waits paused until it is told to take over.

use wusel_engine::session::Session;
use crate::wzlib::{self, Group, GroupState, Order, Out, OutState, Standby};
use wusel_engine::Running;
use crate::state;
use wusel_net::transport::PeerId;
use crate::wz::GAME_ID;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use winit::event_loop::ActiveEventLoop;

/// The save an online match is kept in when it is left in warp mode.
pub const ONLINE_SAVE: &str = "Warp game.s4mp";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Role {
    Offline,
    Host,
    Guest,
}

/// A switch away from this game in progress (A).
struct Switching {
    role: Role,
    to: String,
    /// Seamless: the target in standby. None: a guest that switches the
    /// classic way on `go`.
    out: Option<Out>,
    /// Host: the room's machines.
    group: Option<Group>,
    /// The switch id (guests: the host's).
    id: String,
    /// Host: the "room" message went out.
    room_sent: bool,
    /// Ready reported (host: to the group; guest: to the host).
    ready_sent: bool,
    /// Guest, classic: B's room from the host's "room" message.
    room: Option<Value>,
}

/// Warp-mode switching state of the running game.
#[derive(Default)]
pub struct WarpNet {
    switching: Option<Switching>,
    /// Host: the games each guest can play.
    remote: BTreeMap<PeerId, Vec<String>>,
    /// Guest: our playable list went to the host (or is being scanned).
    playable: Option<std::sync::mpsc::Receiver<Vec<String>>>,
    playable_sent: bool,
    /// B: this process was started in standby.
    standby: Option<StandbyRun>,
    /// Testing (`WUSEL_WARP_SWITCH=<game>:<seconds>`): the host switches the
    /// running match by itself.
    auto_switch: Option<(String, std::time::Instant)>,
}

/// B of a seamless switch.
pub struct StandbyRun {
    sb: Standby,
    /// The hand-off has a room: an online match.
    online: bool,
    host: bool,
    live_set: bool,
    joining: bool,
    ready: bool,
    active: bool,
}

impl StandbyRun {
    /// Could not get ready: A plays on.
    pub fn fail(&mut self, why: &str) {
        self.sb.fail(why);
    }
}

impl WarpNet {
    pub fn new(standby: Option<StandbyRun>) -> WarpNet {
        WarpNet { standby, ..Default::default() }
    }

    /// The guests' playable lists (the host's switch list).
    pub fn remote_lists(&self) -> Vec<Vec<String>> {
        self.remote.values().cloned().collect()
    }

    /// Standby before the take-over: hidden, silent, no input.
    pub fn standing_by(&self) -> bool {
        self.standby.as_ref().is_some_and(|s| !s.active)
    }
}

// ------------------------------------------------------------------ B

/// At every start (desktop): the engine can start in standby; and if this start
/// is a seamless switch, wait for the previous instance to finish its save
/// before anything reads the warp state.
pub fn open_standby() -> Option<StandbyRun> {
    if cfg!(target_os = "android") {
        return None;
    }
    wzlib::declare(GAME_ID, env!("CARGO_PKG_VERSION"));
    let args: Vec<String> = std::env::args().collect();
    let mut sb = Standby::open(&args, GAME_ID)?;
    let online = crate::warp::launch().handoff.as_ref().is_some_and(|h| h.room.is_some());
    let host = sb.hosts_room();
    log::info!("standby: a seamless switch ({})", if !online { "offline" } else if host { "hosting" } else { "joining" });
    let t = std::time::Instant::now();
    while sb.previous_save_pending() && t.elapsed() < std::time::Duration::from_secs(120) {
        sb.report("waiting_for_save", "");
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    sb.report("loading", "");
    Some(StandbyRun { sb, online, host, live_set: false, joining: false, ready: false, active: false })
}

/// The target of a join from B's room message.
fn target_of(room: &Value) -> Option<wusel_engine::online::Target> {
    let id = room["room"].as_str().filter(|r| !r.is_empty())?.to_string();
    if let Some(inv) = room["invite"].as_str().filter(|i| !i.is_empty()) {
        let i = warpzone_core::launch::from_args(&[inv.to_string()]);
        if i.secret.is_some() {
            return Some(wusel_engine::online::Target::Room { id: i.join.unwrap_or(id), secret: i.secret });
        }
    }
    if let Some(c) = room["code"].as_str().filter(|c| !c.is_empty()) {
        return Some(wusel_engine::online::Target::Code(c.to_ascii_uppercase()));
    }
    Some(wusel_engine::online::Target::Room { id, secret: None })
}

/// B, every frame: get ready, wait, take over. Returns the match the warp
/// lobby started on the take-over.
fn poll_standby(r: &mut Running) -> Option<(Session, u32)> {
    let st = state!(r).warp_net.standby.as_mut()?;
    if st.active {
        // after the take-over, while A saves: its status line
        let line = st.sb.status_line();
        if let Some(sc) = r.scene.as_mut() {
            sc.status_line = line.clone();
        }
        if line.is_empty() {
            state!(r).warp_net.standby = None;
        }
        return None;
    }
    if let Some(sc) = r.scene.as_mut() {
        sc.hold = true;
    }
    if !st.ready {
        let hosted = r
            .scene
            .as_ref()
            .and_then(|sc| match &sc.session {
                Session::Host(h) => h.transport.as_any().downcast_ref::<crate::wz::WzTransport>().and_then(|t| t.hosted.clone()),
                _ => None,
            })
            .or_else(|| {
                r.menu
                    .as_ref()
                    .and_then(|m| m.hosted_link())
                    .and_then(|l| l.as_any().downcast_ref::<crate::wz::WzTransport>())
                    .and_then(|t| t.hosted.clone())
            });
        if !st.online {
            if r.scene.is_some() {
                st.ready = true;
            } else if r.menu.is_some() {
                st.sb.fail("no game to load");
                std::process::exit(0);
            }
        } else if st.host {
            if let Some((room, code, invite)) = hosted {
                if !st.live_set {
                    log::info!("standby: hosting room {room}");
                    st.sb.set_live_room(&room, code.as_deref(), Some(&invite));
                    st.live_set = true;
                }
                st.ready = true;
            } else {
                st.sb.report("connecting", "");
            }
        } else if r.scene.is_some() || r.menu.as_ref().is_some_and(|m| m.in_lobby()) {
            st.ready = true;
        } else if !st.joining {
            if let Some(t) = st.sb.room().as_ref().and_then(target_of) {
                log::info!("standby: joining {t}");
                if let Some(m) = r.menu.as_mut() {
                    m.join_room(t);
                    st.joining = true;
                }
            }
            st.sb.report("connecting", "");
        }
        if r.menu.as_ref().is_some_and(|m| m.connect_failed()) {
            let why = r.menu.as_ref().map(|m| m.status.clone()).unwrap_or_default();
            log::warn!("standby: {why}");
            st.sb.fail(&why);
            std::process::exit(0);
        }
        if st.ready {
            log::info!("standby: ready");
            st.sb.ready();
        }
    }
    let mut started = None;
    match st.sb.poll() {
        Order::Wait => {}
        Order::Abort(why) => {
            log::info!("standby: aborted ({why}); exiting");
            std::process::exit(0);
        }
        Order::TakeOver => {
            log::info!("standby: taking over");
            st.active = true;
            st.sb.active();
            r.window.set_visible(true);
            r.window.focus_window();
            r.last_frame = std::time::Instant::now();
            if let Some(sc) = r.scene.as_mut() {
                sc.hold = false;
                sc.audio.start();
            }
            if let Some(m) = r.menu.as_mut() {
                m.start_audio();
                if let Some(wusel_engine::menu::MenuAction::Started(session, ts)) = m.auto_start_now() {
                    started = Some((session, ts));
                }
            }
            r.window.request_redraw();
        }
    }
    started
}

// ------------------------------------------------------------------ A

fn players_json(r: &Running) -> String {
    let device = match r.mode.hints() {
        wusel_engine::input::Hints::Pad(_) => "pad:0",
        _ => "keyboard",
    };
    json!([{ "account": crate::accounts::current(), "device": device, "seat": 0 }]).to_string()
}

fn role(r: &Running) -> Role {
    match r.scene.as_ref().map(|s| &s.session) {
        Some(Session::Host(_)) => Role::Host,
        Some(Session::Guest(_)) => Role::Guest,
        _ => Role::Offline,
    }
}

fn transport(r: &mut Running) -> Option<&mut crate::wz::WzTransport> {
    match &mut r.scene.as_mut()?.session {
        Session::Host(h) => h.transport.as_any_mut().downcast_mut(),
        Session::Guest(g) => g.transport.as_any_mut().downcast_mut(),
        Session::Local { .. } | Session::Replay(_) => None,
    }
}

fn send_all(r: &mut Running, data: &[u8]) {
    if let Some(t) = transport(r) {
        t.send_warp_all(data);
    }
}

fn notice(r: &mut Running, text: String) {
    log::info!("warp: {text}");
    if let Some(sc) = r.scene.as_mut() {
        sc.status_line.clear();
        sc.ui.push_forced(text);
    }
}

fn game_name(id: &str) -> String {
    warpzone_kit::warp::catalog::load()
        .into_iter()
        .find(|e| e.desc.id == id)
        .map_or_else(|| id.to_string(), |e| e.desc.name)
}

/// The classic switch: hand-off file, start the target, exit.
fn switch_classic(r: &mut Running, el: &ActiveEventLoop, to: &str, room: Option<Value>) {
    keep_running_game(r);
    let players = players_json(r);
    let res = if wzlib::available() {
        wzlib::switch(GAME_ID, to, &players, room.as_ref().map(|v| v.to_string()).as_deref())
    } else {
        let players = serde_json::from_str(&players).unwrap_or_default();
        let room = room.and_then(|v| serde_json::from_value(v).ok());
        warpzone_kit::warp::switch_to(GAME_ID, to, players, room).map(|_| ()).map_err(|e| e.to_string())
    };
    match res {
        Ok(()) => {
            log::info!("warp: switched to {to} (classic)");
            el.exit();
        }
        Err(e) => notice(r, tr!("warp-start-failed", game = &game_name(to), reason = &e.to_string())),
    }
}

/// Keep the running game for warp mode: a single-player game as the warp
/// save, an online match as `Warp game.s4mp` (hosting it again resumes it).
pub fn keep_running_game(r: &Running) {
    let Some(sc) = r.scene.as_ref() else { return };
    keep_scene(sc);
}

pub fn keep_scene(sc: &wusel_engine::scene::Scene) {
    match sc.session.roster() {
        None => crate::platform::keep_for_warp(sc),
        Some(roster) => {
            if !crate::warp::active() || sc.finished() || sc.flow.ended.is_some() {
                return;
            }
            let path = wusel_engine::savegame::network_dir().join(ONLINE_SAVE);
            match wusel_engine::savegame::save_network(&path, sc.session.running(), &sc.session.crew_memory(), sc.texture_set, &roster) {
                Ok(()) => {
                    log::info!("warp: online match kept in {}", path.display());
                    crate::warp::record_online_save(&path);
                }
                Err(e) => log::warn!("saving the online match for warp mode: {e:#}"),
            }
        }
    }
}

/// The warp menu picked another game.
pub fn begin_switch(r: &mut Running, el: &ActiveEventLoop, to: String) {
    if state!(r).warp_net.switching.is_some() {
        notice(r, tr!("warp-switch-busy"));
        return;
    }
    let players = players_json(r);
    let role = role(r);
    let seamless = !cfg!(target_os = "android") && wzlib::supported(&to);
    match role {
        Role::Offline if seamless => match Out::begin(GAME_ID, &to, &players, None, None) {
            Ok(out) => {
                let id = out.id();
                log::info!("warp: switching to {to} seamlessly ({id})");
                state!(r).warp_net.switching = Some(Switching {
                    role,
                    to,
                    out: Some(out),
                    group: None,
                    id,
                    room_sent: false,
                    ready_sent: false,
                    room: None,
                });
            }
            Err(e) => {
                log::warn!("warp: seamless switch to {to}: {e}; the classic way");
                switch_classic(r, el, &to, None);
            }
        },
        Role::Offline => switch_classic(r, el, &to, None),
        Role::Host => {
            let peers: Vec<String> = transport(r)
                .map(|t| t.client.peers().iter().map(|p| p.to_string()).collect())
                .unwrap_or_default();
            if !seamless {
                // the target cannot start in standby here: it hosts a new
                // room by itself; the guests follow without one
                log::warn!("warp: {to} has no standby here; switching the classic way");
                let msg = warpzone_kit::warp::WarpMessage::Warp { to: to.clone(), room: String::new() }.encode();
                send_all(r, &msg);
                switch_classic(r, el, &to, Some(json!({"id": "", "host": true})));
                return;
            }
            let (mut group, prepare) = match Group::new(&to, &peers) {
                Ok(g) => g,
                Err(e) => return notice(r, tr!("warp-switch-error", reason = &e.to_string())),
            };
            let id = group.id();
            match Out::begin(GAME_ID, &to, &players, Some(r#"{"id":"","host":true}"#), Some(&id)) {
                Ok(out) => {
                    log::info!("warp: the match switches to {to} ({id}, {} guest(s))", peers.len());
                    send_all(r, &prepare);
                    state!(r).warp_net.switching = Some(Switching {
                        role,
                        to,
                        out: Some(out),
                        group: Some(group),
                        id,
                        room_sent: false,
                        ready_sent: false,
                        room: None,
                    });
                }
                Err(e) => {
                    let _ = group.abort(&e);
                    notice(r, tr!("warp-start-failed", game = &game_name(&to), reason = &e.to_string()));
                }
            }
        }
        Role::Guest => notice(r, tr!("warp-host-switches")),
    }
}

fn msg_type(data: &[u8]) -> Option<(String, Value)> {
    let v: Value = serde_json::from_slice(data).ok()?;
    Some((v["type"].as_str()?.to_string(), v))
}

/// A guest got the host's `prepare`.
fn guest_prepare(r: &mut Running, host: PeerId, data: &[u8], v: &Value) {
    let (Some(to), Some(id)) = (v["to"].as_str(), v["switch"].as_str()) else { return };
    let (to, id) = (to.to_string(), id.to_string());
    let room = v["room"].as_str().unwrap_or_default().to_string();
    let players = players_json(r);
    let seamless = !cfg!(target_os = "android") && wzlib::supported(&to);
    let out = if seamless {
        let hr = json!({"id": room, "host": false}).to_string();
        match Out::begin(GAME_ID, &to, &players, Some(&hr), Some(&id)) {
            Ok(mut out) => {
                if !room.is_empty() {
                    out.room_message(data);
                }
                Some(out)
            }
            Err(e) => {
                log::warn!("warp: standby of {to}: {e}; the classic way on go");
                None
            }
        }
    } else {
        None
    };
    log::info!("warp: the host switches to {to} ({id}, {})", if out.is_some() { "seamless" } else { "classic" });
    if out.is_none() {
        let ready = wzlib::ready_json(&id, false);
        if let Some(t) = transport(r) {
            t.send_warp(host, &ready);
        }
    }
    let room = (!room.is_empty()).then(|| json!({"room": room}));
    state!(r).warp_net.switching =
        Some(Switching { role: Role::Guest, to, out, group: None, id, room_sent: false, ready_sent: false, room });
}

/// Host: what the group decided.
fn group_decided(r: &mut Running, st: GroupState) {
    let Some(s) = state!(r).warp_net.switching.as_mut() else { return };
    match st {
        GroupState::Waiting => {}
        GroupState::AllReady => {
            let go = s.group.as_ref().map(|g| g.go()).unwrap_or_default();
            log::info!("warp: everybody is ready: go");
            if let Some(o) = s.out.as_mut() {
                o.take_over();
            }
            send_all(r, &go);
            freeze(r);
        }
        GroupState::Aborted => {
            let abort = s.group.as_mut().map(|g| g.abort("aborted")).unwrap_or_default();
            if let Some(o) = s.out.as_mut() {
                o.abort("aborted");
            }
            let to = s.to.clone();
            state!(r).warp_net.switching = None;
            send_all(r, &abort);
            notice(r, tr!("warp-switch-off", game = &game_name(&to)));
        }
    }
}

/// Warp-channel traffic of an online match.
fn poll_messages(r: &mut Running, el: &ActiveEventLoop) {
    let role = role(r);
    let Some(t) = transport(r) else { return };
    let inbox = std::mem::take(&mut t.warp_inbox);
    let left = std::mem::take(&mut t.warp_left);
    // guests tell the host which games they can play
    if role == Role::Guest && !state!(r).warp_net.playable_sent {
        match state!(r).warp_net.playable.as_ref().map(|rx| rx.try_recv()) {
            None => {
                let (tx, rx) = std::sync::mpsc::channel();
                std::thread::spawn(move || {
                    let games = wzlib::playable().unwrap_or_else(|| {
                        let catalog = warpzone_kit::warp::catalog::load();
                        warpzone_kit::warp::local_availability(&catalog)
                            .into_iter()
                            .filter(|a| a.playable())
                            .map(|a| a.id)
                            .collect()
                    });
                    let _ = tx.send(games);
                });
                state!(r).warp_net.playable = Some(rx);
            }
            Some(Ok(games)) => {
                log::info!("warp: {} playable game(s) reported to the host", games.len());
                let msg = warpzone_kit::warp::WarpMessage::Playable { games }.encode();
                send_all(r, &msg);
                state!(r).warp_net.playable_sent = true;
                state!(r).warp_net.playable = None;
            }
            Some(Err(std::sync::mpsc::TryRecvError::Empty)) => {}
            Some(Err(_)) => state!(r).warp_net.playable_sent = true,
        }
    }
    for peer in left {
        state!(r).warp_net.remote.remove(&peer);
        if role == Role::Host {
            let st = state!(r).warp_net.switching.as_mut().and_then(|s| s.group.as_mut()).map(|g| g.peer_left(&peer.to_string()));
            if let Some(st) = st {
                group_decided(r, st);
            }
        }
    }
    for (peer, data) in inbox {
        let Some((kind, v)) = msg_type(&data) else { continue };
        match (role, kind.as_str()) {
            (Role::Host, "playable") => {
                let games: Vec<String> = serde_json::from_value(v["games"].clone()).unwrap_or_default();
                state!(r).warp_net.remote.insert(peer, games);
            }
            (Role::Host, _) => {
                let st = state!(r).warp_net.switching.as_mut().and_then(|s| s.group.as_mut()).map(|g| g.message(&peer.to_string(), &data));
                if let Some(st) = st {
                    group_decided(r, st);
                }
            }
            (Role::Guest, "prepare") => guest_prepare(r, peer, &data, &v),
            (Role::Guest, "room") => {
                if let Some(s) = state!(r).warp_net.switching.as_mut() {
                    if let Some(o) = s.out.as_mut() {
                        o.room_message(&data);
                    }
                    s.room = Some(v);
                }
            }
            (Role::Guest, "go") => {
                let Some(s) = state!(r).warp_net.switching.as_mut() else { continue };
                if let Some(o) = s.out.as_mut() {
                    log::info!("warp: go");
                    o.take_over();
                    freeze(r);
                } else {
                    let to = s.to.clone();
                    let room = s.room.as_ref().and_then(|v| v["room"].as_str().map(str::to_string));
                    let mut hr = json!({"id": room.unwrap_or_default(), "host": false});
                    if let Some(c) = s.room.as_ref().and_then(|v| v["code"].as_str()) {
                        hr["code"] = json!(c);
                    }
                    state!(r).warp_net.switching = None;
                    switch_classic(r, el, &to, Some(hr));
                    return;
                }
            }
            (Role::Guest, "abort") => {
                if let Some(mut s) = state!(r).warp_net.switching.take() {
                    if let Some(o) = s.out.as_mut() {
                        o.abort(v["reason"].as_str().unwrap_or("aborted"));
                    }
                    notice(r, tr!("warp-switch-off", game = &game_name(&s.to)));
                }
            }
            (Role::Guest, "warp") => {
                // a host without standby: follow it the classic way
                let to = v["to"].as_str().unwrap_or_default().to_string();
                let room = v["room"].as_str().unwrap_or_default().to_string();
                if !to.is_empty() {
                    let hr = (!room.is_empty()).then(|| json!({"id": room, "host": false}));
                    switch_classic(r, el, &to, hr);
                    return;
                }
            }
            _ => {}
        }
    }
}

/// A, every frame: drive the switch.
fn poll_switch(r: &mut Running, el: &ActiveEventLoop) {
    let Some(s) = state!(r).warp_net.switching.as_mut() else { return };
    let Some(out) = s.out.as_mut() else { return };
    let state = out.poll();
    // host: B's room is open: tell everybody
    if s.role == Role::Host && !s.room_sent {
        if let (Some(v), Some(g)) = (out.room_json(), s.group.as_mut()) {
            if let Some(room) = v["room"].as_str().filter(|r| !r.is_empty()) {
                let msg = g.send_room(room, v["code"].as_str(), v["invite"].as_str());
                s.room_sent = true;
                log::info!("warp: the new room is {room}");
                send_all(r, &msg);
            }
        }
    }
    let Some(s) = state!(r).warp_net.switching.as_mut() else { return };
    match state {
        OutState::Loading | OutState::Ready if s.ready_sent || state == OutState::Loading => {
            let line = match &s.group {
                Some(g) if s.ready_sent => g.status_line(),
                _ => s.out.as_ref().map(|o| o.status_line()).unwrap_or_default(),
            };
            if let Some(sc) = r.scene.as_mut() {
                sc.status_line = line;
            }
        }
        OutState::Loading => {}
        OutState::Ready => {
            s.ready_sent = true;
            match s.role {
                Role::Offline => {
                    if let Some(o) = s.out.as_mut() {
                        o.take_over();
                    }
                }
                Role::Host => {
                    let st = s.group.as_mut().map_or(GroupState::AllReady, |g| g.local_ready());
                    group_decided(r, st);
                }
                Role::Guest => {
                    let ready = wzlib::ready_json(&s.id, true);
                    log::info!("warp: ready, waiting for the host's go");
                    send_all(r, &ready);
                }
            }
        }
        OutState::Active => finish(r, el),
        OutState::Failed(e) => {
            let mut s = state!(r).warp_net.switching.take().unwrap();
            log::warn!("warp: switching to {} failed: {e}", s.to);
            if let Some(g) = s.group.as_mut() {
                let abort = g.abort(&e);
                send_all(r, &abort);
            } else if s.role == Role::Guest {
                let abort = json!({"type": "abort", "switch": s.id, "reason": e}).to_string();
                send_all(r, abort.as_bytes());
            }
            if let Some(sc) = r.scene.as_mut() {
                sc.frozen = false;
            }
            notice(r, ktr!("wz-seamless-failed", game = &game_name(&s.to), reason = &e.to_string()));
        }
    }
}

/// The match goes on in the other game: this one stops (no ticks, no
/// rejoining or host migration when the others leave it).
fn freeze(r: &mut Running) {
    if let Some(sc) = r.scene.as_mut() {
        sc.frozen = true;
    }
}

/// B took over: hide, go silent, save in peace, exit.
fn finish(r: &mut Running, el: &ActiveEventLoop) {
    let Some(mut s) = state!(r).warp_net.switching.take() else { return };
    log::info!("warp: {} took over; saving and leaving", s.to);
    r.window.set_visible(false);
    if let Some(sc) = r.scene.as_mut() {
        sc.audio.mute(true);
        sc.frozen = true;
    }
    if let Some(o) = s.out.as_mut() {
        o.saving("");
    }
    keep_running_game(r);
    if let Some(sc) = r.scene.as_mut() {
        sc.session.leave_ranked();
    }
    drop(s.out.take()); // wz_warp_out_done
    el.exit();
}

/// Every frame (also while hidden): standby, warp messages, the switch.
/// Returns a match to show (a seamless switch took over a warp lobby).
pub fn poll(r: &mut Running, el: &ActiveEventLoop) -> Option<(Session, u32)> {
    let started = poll_standby(r);
    if r.scene.as_ref().is_some_and(|s| !s.frozen && !s.hold) {
        if state!(r).warp_net.auto_switch.is_none() {
            if let Some((to, secs)) = std::env::var("WUSEL_WARP_SWITCH").ok().and_then(|v| {
                let (g, s) = v.split_once(':')?;
                Some((g.to_string(), s.parse::<u64>().ok()?))
            }) {
                state!(r).warp_net.auto_switch = Some((to, std::time::Instant::now() + std::time::Duration::from_secs(secs)));
            }
        }
        let due = state!(r).warp_net.auto_switch.as_ref().is_some_and(|(to, t)| !to.is_empty() && std::time::Instant::now() >= *t);
        if due && role(r) != Role::Guest {
            let to = std::mem::take(&mut state!(r).warp_net.auto_switch.as_mut().unwrap().0);
            log::info!("warp: WUSEL_WARP_SWITCH: switching to {to}");
            begin_switch(r, el, to);
        }
    }
    poll_messages(r, el);
    poll_switch(r, el);
    started
}

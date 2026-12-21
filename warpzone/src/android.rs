//! Android: the Warpzone launcher's extras (`warpzone.args`,
//! `warpzone.identity`, `warpzone.players`), its folders for sent game data,
//! and restarting when the launcher starts us again for something else.

use std::path::{Path, PathBuf};

/// The launcher's extras: the identity/players become our accounts, the
/// arguments the game's (warp mode reads them from here: an Android app
/// has no command line). Called with `WUSEL_HOME` set to the app's files.
pub fn start() -> Vec<String> {
    let args = wusel_engine::android::string_array_extra("warpzone.args");
    if !args.is_empty() {
        log::info!("launcher arguments: {args:?}");
    }
    let identity = wusel_engine::android::intent_string("warpzone.identity");
    let players = wusel_engine::android::intent_string("warpzone.players");
    if let Some(home) = std::env::var_os("WUSEL_HOME").map(PathBuf::from) {
        // Warpzone's own files (identity, mods) in the app's files; set
        // before the first Warpzone call
        let wz = home.join("warpzone");
        let _ = std::fs::create_dir_all(&wz);
        // SAFETY: still single-threaded (before the event loop and any game thread)
        unsafe { std::env::set_var("WARPZONE_HOME", &wz) };
        // the player picked in the launcher, before any client exists
        adopt_launcher_players(players.as_deref(), identity.as_deref());
    }
    crate::warp::set_launch_args(&args);
    args
}

/// Game data sent from another device by the launcher ("Send to my other
/// devices": Download/Warpzone/<game id>/<folder>/).
pub fn data_folders() -> Vec<PathBuf> {
    let root = Path::new("/storage/emulated/0");
    let mut v = Vec::new();
    let wz = root.join("Download/Warpzone").join(crate::wz::GAME_ID);
    v.push(wz.clone());
    if let Ok(rd) = std::fs::read_dir(&wz) {
        let mut sub: Vec<PathBuf> = rd.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
        sub.sort();
        v.extend(sub);
    }
    v
}

/// The launcher's players become our accounts (`warpzone.players`, see
/// `launcher_players`), else its current player's key (older launchers).
/// Returns whether the primary key changed.
fn adopt_launcher_players(players: Option<&str>, identity: Option<&str>) -> bool {
    if let Some(json) = players {
        match crate::launcher_players::adopt_players(json) {
            Ok(changed) => {
                log::info!("accounts: the launcher's players adopted (primary changed: {changed})");
                return changed;
            }
            Err(e) => log::warn!("launcher players ignored: {e}"),
        }
    }
    if let Some(hex) = identity {
        match warpzone_core::launch::adopt_identity(hex) {
            Ok(changed) => {
                if changed {
                    log::info!("identity: the launcher's player key adopted");
                }
                return changed;
            }
            Err(e) => log::warn!("launcher identity ignored: {e}"),
        }
    }
    false
}

/// The launcher started us again while we were running and its intent asks
/// for a restart ([`crate::relaunch::needs_restart`]).
pub fn new_launch_pending() -> bool {
    if !wusel_engine::android::take_new_intent() {
        return false;
    }
    let args = wusel_engine::android::string_array_extra("warpzone.args");
    let identity = wusel_engine::android::intent_string("warpzone.identity");
    let players = wusel_engine::android::intent_string("warpzone.players");
    // the launcher's current player: the first of its players, else its key
    let key = players.as_deref().and_then(crate::launcher_players::primary_seed).or(identity.clone());
    let current = std::fs::read_to_string(warpzone_core::paths::identity_file()).ok();
    let mut restart = crate::relaunch::needs_restart(&args, key.as_deref(), current.as_deref());
    if !restart && players.is_some() {
        // same player, maybe other further players: take them over now (the
        // account row reads the list whenever it opens); restart when the
        // account in play went away
        let changed = adopt_launcher_players(players.as_deref(), identity.as_deref());
        let gone = !warpzone_core::accounts::Accounts::open().list().is_ok_and(|l| {
            let cur = crate::accounts::current();
            l.iter().any(|a| a.id == cur)
        });
        restart = changed || gone;
    }
    log::info!("launcher intent while running: {args:?}, restart: {restart}");
    restart
}

pub fn restart() {
    wusel_engine::android::restart();
}

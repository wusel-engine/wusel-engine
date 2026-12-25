//! Warp mode (warpzone-game.md §8): the Warpzone launcher's ⚡ button starts
//! the game with `--warpzone-warp`, which skips the menus. It resumes the
//! game the same players left running, or starts a new game with the same
//! settings as last time.
//!
//! The state lives per player set under the synced key `_wz.warp` of every
//! player's account (`warpzone_kit::warp`), so the set can go on from
//! whichever machine it plays next. It is written whenever a single-player
//! game starts, is saved or ends. Leaving a running game writes a save
//! (`LAST_GAME`) so there is always something to resume.

use wusel_engine::spmenu::Launch;
use wusel_match::ai::{Computer, S4_OWN};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use warpzone_kit::warp::{self as kw, KvStore, WarpLaunch, WarpState};

/// The save written when the player leaves a running game.
pub const LAST_GAME: &str = "Last game";

/// This process's warp arguments (`--warpzone-warp`, `--warpzone-players`,
/// `--warpzone-handoff`).
pub fn launch() -> &'static WarpLaunch {
    LAUNCH.get_or_init(|| {
        let args: Vec<String> = std::env::args().collect();
        from_args_with_default(&args[1.min(args.len())..])
    })
}

/// `--warpzone-*` arguments (without the program name) plus Warpzone's
/// *Start games in warp mode*.
fn from_args_with_default(args: &[String]) -> WarpLaunch {
    let mut l = WarpLaunch::from_args(args)
        .with_party(std::env::var(kw::PARTY_ENV).ok().as_deref())
        .with_inputs(std::env::var(kw::INPUTS_ENV).ok().as_deref())
        .with_vanilla(std::env::var(warpzone_kit::vanilla::ENV).ok().as_deref());
    if !l.party.is_empty() {
        log::info!(
            "warp: launcher party: {}",
            l.party.iter().map(|p| format!("seat {} = {} on {}", p.seat, if p.account.is_empty() { "guest" } else { &p.account }, p.device)).collect::<Vec<_>>().join(", ")
        );
    }
    let setting = || {
        std::fs::read_to_string(warpzone_kit::settings::path())
            .ok()
            .and_then(|t| serde_json::from_str::<Value>(&t).ok())
            .is_some_and(|v| v["warp_by_default"].as_bool() == Some(true))
    };
    let env = std::env::var("WARPZONE_WARP").ok();
    if !l.warp && !l.vanilla && enabled() && warps_by_default(args, env.as_deref(), setting) {
        log::info!("warp: started in warp mode by default");
        l.warp = true;
    }
    l
}

/// Warpzone 0.3.11's *Start games in warp mode* (launcher.md "Warp"): a
/// start without any `--warpzone-*` argument or invite link (a desktop
/// icon, the game's own Steam entry) warps when the common settings say
/// `"warp_by_default": true`. `WARPZONE_WARP=0` (the launcher's *Start
/// with menus*) keeps the menus, `1` forces warp mode.
fn warps_by_default(args: &[String], env: Option<&str>, setting: impl FnOnce() -> bool) -> bool {
    match env.map(str::trim) {
        Some("0") => return false,
        Some("1") => return true,
        _ => {}
    }
    // `--warpzone-players <ids>` alone only picks the players (Android
    // launcher 0.3.22 passes it after a player switch): still warps
    let mut launcher_arg = false;
    let mut it = args.iter();
    while let Some(a) = it.next() {
        if a == "--warpzone-players" {
            it.next();
        } else if a.starts_with("--warpzone-players=") {
        } else if a.starts_with("--warpzone-") || a.starts_with("warpzone://") || a.contains("/join/") {
            launcher_arg = true;
        }
    }
    !launcher_arg && std::env::var_os("WARPZONE_JOIN").is_none_or(|v| v.is_empty()) && setting()
}

static LAUNCH: OnceLock<WarpLaunch> = OnceLock::new();

/// The launcher's arguments when they are not the process's own (Android:
/// the `warpzone.args` extra). Call before anything reads [`launch`].
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
pub fn set_launch_args(args: &[String]) {
    if LAUNCH.set(from_args_with_default(args)).is_err() {
        log::warn!("warp: launch arguments were read before they were set");
    }
}

/// Vanilla mode (kit.md "Vanilla mode", Warpzone 0.3.48): started with
/// `--warpzone-vanilla` / `WARPZONE_VANILLA=1` (Android: in `warpzone.args`),
/// the game shows nothing Warpzone adds — no warp, no accounts, rooms,
/// friends, ladder, replays menu or sync prompts.
pub fn vanilla() -> bool {
    launch().vanilla
}

static ACTIVE: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(2);

/// In warp mode (started by the launcher's Warp button or the main menu's):
/// Esc / START opens the warp menu instead of going to the main menu.
pub fn active() -> bool {
    match ACTIVE.load(std::sync::atomic::Ordering::Relaxed) {
        2 => launch().warp,
        v => v == 1,
    }
}

/// Enter (the Warp button) or leave (the warp menu's Quit) warp mode.
pub fn set_active(on: bool) {
    ACTIVE.store(on as u8, std::sync::atomic::Ordering::Relaxed);
}

/// The warp menu's game-mode summary: "Free game · Conflict · Map name".
pub fn summary() -> String {
    let Some(s) = load() else {
        return "Wusel Engine".into();
    };
    let map = s.settings["map"]
        .as_str()
        .and_then(|m| Path::new(m).file_stem().map(|f| f.to_string_lossy().into_owned()))
        .unwrap_or_default();
    let mut parts = vec![tr!(match s.mode.as_str() {
        "campaign" => "warp-kind-campaign",
        "tutorial" => "warp-kind-tutorial",
        _ => "warp-kind-free",
    })];
    if let Some(m) = s.settings["mode"].as_u64() {
        parts.push(tr!(match m {
            1 => "warp-mode-conflict",
            2 => "warp-mode-cooperation",
            3 => "warp-mode-economy",
            5 => "warp-mode-free-settle",
            _ => "warp-mode-custom",
        }));
    }
    if !map.is_empty() {
        parts.push(map);
    }
    parts.join(" · ")
}

/// Local account ids of the players, in seat order: the launcher's, else
/// the account this machine plays with; seat 1 is always the account in
/// play (it may have switched in the set-up screens).
pub fn players() -> Vec<String> {
    let mut l = launch().players.clone();
    let me = crate::accounts::current();
    match l.first_mut() {
        Some(p) => *p = me,
        None => l.push(me),
    }
    l
}

/// The launcher's party (`WARPZONE_PARTY`, integration.md "The launcher's
/// party"): the device of every seat in seat order (seat 0 = the main
/// player), `pad:<guid>#<n>`, `keyboard`, `touch` or `""` for an unknown
/// one. Empty without a party. Split screen seats its views by it.
pub fn party_devices() -> Vec<String> {
    party_devices_of(launch())
}

fn party_devices_of(l: &WarpLaunch) -> Vec<String> {
    let seats = l.party.iter().map(|p| p.seat).max().map_or(0, |m| m as usize + 1);
    (0..seats.min(8))
        .map(|s| l.device_for_seat(s as u32).unwrap_or("").to_string())
        .collect()
}

/// How many players the launcher's party seats (0 without one): the
/// default number of split-screen views in the free-game set-up.
pub fn party_size() -> usize {
    party_devices().len()
}

fn stores(players: &[String]) -> Vec<warpzone_core::sync::Store> {
    let accounts = warpzone_core::accounts::Accounts::open();
    players
        .iter()
        .filter_map(|p| match accounts.sync(p, crate::wz::GAME_ID) {
            Ok(s) => Some(s),
            Err(e) => {
                log::info!("warp: no sync store for {p}: {e}");
                None
            }
        })
        .collect()
}

fn load() -> Option<WarpState> {
    let players = players();
    let stores = stores(&players);
    let refs: Vec<&dyn KvStore> = stores.iter().map(|s| s as &dyn KvStore).collect();
    kw::load_state(&refs, &players)
}

fn store(state: &WarpState) {
    let players = players();
    let mut stores = stores(&players);
    let mut refs: Vec<&mut dyn KvStore> = stores.iter_mut().map(|s| s as &mut dyn KvStore).collect();
    if let Err(e) = kw::save_state(&mut refs, &players, state) {
        log::warn!("warp state: {e}");
    }
}

/// Warp mode can start: there is always a game to resume, the last
/// settings or a random free game.
pub fn ready() -> bool {
    recording() && wusel_formats::install::find().is_some()
}

/// What warp mode starts.
pub enum Start {
    /// Load this save.
    Resume(PathBuf),
    /// A new game with the last settings.
    New(Launch),
}

/// The game to start in warp mode: the one left running, else a new one
/// with the last settings, else (nothing recorded yet) a random free game.
/// None only without game data.
pub fn start() -> Option<Start> {
    let state = load();
    if let Some(save) = state.as_ref().and_then(|s| s.save.as_ref()) {
        let p = PathBuf::from(save);
        if p.is_file() {
            return Some(Start::Resume(p));
        }
        log::info!("warp: save {save} is not on this machine; starting anew");
    }
    start_new(state.as_ref()).map(Start::New)
}

fn start_new(state: Option<&WarpState>) -> Option<Launch> {
    let data = wusel_formats::install::find()?;
    if let Some(l) = state.and_then(|s| launch_from_json(&s.settings, &data)) {
        return Some(l);
    }
    log::info!("warp: no game recorded yet; a random free game");
    wusel_engine::spmenu::SpMenu::random_free_game(&data)
}

/// The settings of the last single-player game (the warp menu's mode page
/// starts from them); None if nothing was recorded or the map is gone.
pub fn last_launch() -> Option<Launch> {
    let state = load()?;
    let data = wusel_formats::install::find()?;
    launch_from_json(&state.settings, &data)
}

/// The game warp mode meant to resume cannot be loaded: forget it and
/// start a new one instead (last settings, else a random free game).
pub fn resume_failed() -> Option<Launch> {
    let state = load();
    record_ended();
    start_new(state.as_ref())
}

/// The map path as stored: relative to the game folder when inside it, so
/// another machine finds the same map in its own copy.
fn map_ref(map: &Path, data: Option<&Path>) -> String {
    data.and_then(|d| map.strip_prefix(d).ok())
        .unwrap_or(map)
        .to_string_lossy()
        .replace('\\', "/")
}

fn launch_json(l: &Launch) -> Value {
    let data = wusel_formats::install::find();
    json!({
        "map": map_ref(&l.map, data.as_deref()),
        "difficulty": l.difficulty,
        "slots": l.slots,
        "tribes": l.tribes,
        "start_resources": l.start_resources,
        "mode": l.mode,
        "changes": l.changes,
    })
}

fn launch_from_json(v: &Value, data: &Path) -> Option<Launch> {
    let map = v.get("map")?.as_str()?;
    let random = wusel_match::setup::random::is_name(Path::new(map));
    let map = if random {
        // a random map: generated from its name, no file
        PathBuf::from(map)
    } else if Path::new(map).is_absolute() {
        PathBuf::from(map)
    } else {
        data.join(map)
    };
    if !random && !map.is_file() {
        log::info!("warp: map {} not found", map.display());
        return None;
    }
    let get = |k: &str| v.get(k).cloned().unwrap_or(Value::Null);
    Some(Launch {
        map,
        difficulty: get("difficulty").as_u64().unwrap_or(0) as u8,
        slots: serde_json::from_value(get("slots")).ok().flatten(),
        tribes: serde_json::from_value(get("tribes")).unwrap_or_default(),
        start_resources: get("start_resources").as_u64().map(|n| n as u8),
        mode: get("mode").as_u64().map(|n| n as u8),
        views: Vec::new(),
        changes: serde_json::from_value(get("changes")).unwrap_or_default(),
    })
}

fn mode_of(l: &Launch) -> &'static str {
    let m = l.map.to_string_lossy().to_ascii_lowercase();
    if m.contains("campaign") {
        "campaign"
    } else if m.contains("tutorial") {
        "tutorial"
    } else {
        "free"
    }
}

fn enabled() -> bool {
    // offscreen shots and headless runs never touch the player's accounts
    static E: OnceLock<bool> = OnceLock::new();
    *E.get_or_init(|| {
        std::env::var_os("WUSEL_NO_WARP").is_none()
            && !std::env::args().any(|a| a == "--shot" || a == "--headless")
    })
}

/// Warp state is kept (not in vanilla mode: the original has no warp).
fn recording() -> bool {
    enabled() && !vanilla()
}

/// A single-player game started with these settings.
pub fn record_new(l: &Launch) {
    if !recording() {
        return;
    }
    let mut settings = launch_json(l);
    // the online settings live on beside the single-player ones
    if let Some(o) = load().map(|s| s.settings["online"].clone()).filter(|o| !o.is_null()) {
        settings["online"] = o;
    }
    store(&WarpState {
        mode: mode_of(l).into(),
        settings,
        save: None,
        updated_at: warpzone_kit::unix_now(),
    });
}

/// The online match warp mode starts (`--warpzone-warp --warpzone-host`,
/// or a switch into this game that this machine hosts): the save to host again,
/// else a new lobby with the last online settings.
pub type Online = wusel_engine::rooms::HostAgain;

fn state_or_empty() -> WarpState {
    load().unwrap_or_else(|| WarpState {
        mode: "free".into(),
        settings: Value::Null,
        save: None,
        updated_at: 0,
    })
}

fn set_online(f: impl FnOnce(&mut Value)) {
    if !recording() {
        return;
    }
    let mut s = state_or_empty();
    if !s.settings.is_object() {
        s.settings = json!({});
    }
    if !s.settings["online"].is_object() {
        s.settings["online"] = json!({});
    }
    f(&mut s.settings["online"]);
    s.updated_at = warpzone_kit::unix_now();
    store(&s);
}

/// The host started an online match: map, seats (team, computer player),
/// start resources, its own tribe, how many humans.
pub fn record_online(map: &Path, seats: &[(u8, Option<Computer>)], resources: u8, tribe: u8, humans: usize) {
    let data = wusel_formats::install::find();
    let map = map_ref(map, data.as_deref());
    set_online(|o| {
        *o = json!({
            "map": map,
            "seats": seats.iter().map(seat_to_json).collect::<Vec<_>>(),
            "resources": resources,
            "tribe": tribe,
            "humans": humans,
            "save": null,
        })
    });
}

/// The online match was saved here when it was left: hosting it again
/// resumes it.
pub fn record_online_save(path: &Path) {
    let p = path.to_string_lossy().into_owned();
    set_online(|o| o["save"] = json!(p));
}

/// The online match ended: the next one starts anew with its settings.
pub fn record_online_ended() {
    if load().is_some_and(|s| !s.settings["online"]["save"].is_null()) {
        set_online(|o| o["save"] = Value::Null);
    }
}

/// What an online warp match starts from: the last one, else (nothing
/// recorded yet) two players together against two computer players on a
/// random map.
pub fn online() -> Option<Online> {
    load()
        .and_then(|s| online_from_json(&s.settings["online"], wusel_formats::install::find().as_deref()))
        .or_else(|| {
            log::info!("warp: no online match recorded yet; two players against two computers");
            Some(first_online())
        })
}

fn first_online() -> Online {
    let seed = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.subsec_nanos() % 1_000_000);
    let p = wusel_game::randmap::Params { seed, size: 512, players: 4, ..Default::default() };
    let computer = Some(Computer::new(S4_OWN, 2));
    Online {
        map: Some(wusel_match::setup::random::path_of(&p)),
        seats: vec![(1, None), (1, None), (2, computer.clone()), (2, computer)],
        resources: 2,
        tribe: None,
        humans: 2,
        save: None,
    }
}

/// `[team, level, "id"]`; level 0 for people. Up to 0.4 there was no id: the
/// only computer player was the one of Settlers IV.
fn seat_to_json((team, computer): &(u8, Option<Computer>)) -> Value {
    match computer {
        Some(c) => json!([team, c.level, c.ai]),
        None => json!([team, 0]),
    }
}

fn seat_from_json(v: &Value) -> (u8, Option<Computer>) {
    let number = |i: usize| v[i].as_u64().and_then(|n| u8::try_from(n).ok()).unwrap_or(0);
    let ai = v[2].as_str().unwrap_or(S4_OWN).to_owned();
    (number(0), (number(1) > 0).then(|| Computer::new(&ai, number(1))))
}

fn online_from_json(o: &Value, data: Option<&Path>) -> Option<Online> {
    if !o.is_object() {
        return None;
    }
    let map = o["map"].as_str().map(|m| {
        if wusel_match::setup::random::is_name(Path::new(m)) || Path::new(m).is_absolute() {
            PathBuf::from(m)
        } else {
            data.map_or_else(|| PathBuf::from(m), |d| d.join(m))
        }
    });
    let save = o["save"].as_str().map(PathBuf::from).filter(|p| p.is_file());
    if map.is_none() && save.is_none() {
        return None;
    }
    Some(Online {
        map,
        seats: o["seats"].as_array().map(|s| s.iter().map(seat_from_json).collect()).unwrap_or_default(),
        resources: o["resources"].as_u64().unwrap_or(2) as u8,
        tribe: o["tribe"].as_u64().map(|t| t as u8),
        humans: o["humans"].as_u64().unwrap_or(2) as usize,
        save,
    })
}

/// The running game was saved here: warp mode resumes it.
pub fn record_save(path: &Path) {
    if !recording() {
        return;
    }
    let mut s = state_or_empty();
    s.save = Some(path.to_string_lossy().into_owned());
    s.updated_at = warpzone_kit::unix_now();
    store(&s);
}

/// The game ended (won, lost, left by its script): warp mode starts the
/// next one with the same settings.
pub fn record_ended() {
    if !recording() {
        return;
    }
    if let Some(mut s) = load() {
        s.save = None;
        s.updated_at = warpzone_kit::unix_now();
        store(&s);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Nothing recorded yet: warp mode still lands in a game.
    #[test]
    fn random_game_when_nothing_recorded() {
        crate::test_platform();
        let Some(d) = wusel_formats::install::find() else {
            return;
        };
        let l = wusel_engine::spmenu::SpMenu::random_free_game(&d).expect("a solo map with conflict mode");
        assert!(l.map.is_file());
        let slots = l.slots.unwrap();
        assert_eq!(slots.len(), l.tribes.len());
        assert_eq!((slots[0].kind, slots[1].kind), (1, 3));
        assert_eq!(l.mode, Some(1));
        let rules = std::sync::Arc::new(wusel_game::rules::Rules::load(&d, false).unwrap());
        assert!(wusel_engine::launch_game(&wusel_engine::spmenu::Launch { slots: Some(slots), ..l }, rules).is_ok());
    }

    /// A map that is made from a key has no file, only its name.
    #[test]
    fn a_random_map_is_found_again() {
        crate::test_platform();
        let Some(d) = wusel_formats::install::find() else {
            return;
        };
        let l = wusel_engine::spmenu::SpMenu::random_free_game(&d).expect("a solo map with conflict mode");
        let map = first_online().map.unwrap();
        assert!(map.extension().is_some_and(|e| e == "s4world"), "{}", map.display());
        let found = launch_from_json(&launch_json(&wusel_engine::spmenu::Launch { map: map.clone(), ..l }), &d);
        assert_eq!(found.map(|l| l.map), Some(map));
    }

    /// The launcher's Warp: `--warpzone-warp --warpzone-handoff <file>
    /// --warpzone-players <ids>`; the values are no map to open.
    #[test]
    fn launcher_args_are_no_map() {
        crate::test_platform();
        let a = ["--warpzone-warp", "--warpzone-handoff", "/tmp/h.json", "--warpzone-players", "primary,a1"];
        let args = wusel_engine::parse_args_from(a.iter().map(|s| s.to_string())).unwrap();
        assert!(!args.explicit, "a launcher value was taken for a map");
    }

    #[test]
    fn vanilla_never_warps() {
        crate::test_platform();
        let a = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let l = from_args_with_default(&a(&["--warpzone-vanilla", "--warpzone-warp"]));
        assert!(l.vanilla && !l.warp);
        let l = from_args_with_default(&a(&["--warpzone-warp"]));
        assert!(!l.vanilla && l.warp);
        let args = wusel_engine::parse_args_from(a(&["--warpzone-vanilla"]).into_iter()).unwrap();
        assert!(!args.explicit, "the vanilla flag was taken for a map");
    }

    #[test]
    fn warp_by_default_rule() {
        crate::test_platform();
        let a = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        // a plain start follows the setting
        assert!(warps_by_default(&[], None, || true));
        assert!(!warps_by_default(&[], None, || false));
        // Start with menus / forced warp
        assert!(!warps_by_default(&[], Some("0"), || true));
        assert!(warps_by_default(&[], Some("1"), || false));
        // the launcher's arguments and invite links never warp by default
        assert!(!warps_by_default(&a(&["--warpzone-join", "r1"]), None, || true));
        assert!(!warps_by_default(&a(&["--warpzone-host"]), None, || true));
        assert!(!warps_by_default(&a(&["warpzone://join/abc#k"]), None, || true));
        // picking the players is no launcher start of its own
        assert!(warps_by_default(&a(&["--warpzone-players", "primary"]), None, || true));
        assert!(warps_by_default(&a(&["--warpzone-players=primary"]), None, || true));
        assert!(!warps_by_default(&a(&["--warpzone-players", "primary"]), None, || false));
        assert!(!warps_by_default(&a(&["--warpzone-players", "primary", "--warpzone-host"]), None, || true));
    }

    #[test]
    fn online_roundtrip() {
        crate::test_platform();
        let o = json!({"map": "Map/User/a.map", "seats": [[1, 0], [2, 0], [2, 3]], "resources": 3, "tribe": 1, "humans": 2, "save": null});
        let on = online_from_json(&o, Some(Path::new("/g"))).unwrap();
        assert_eq!(on.map.as_deref(), Some(Path::new("/g/Map/User/a.map")));
        let hard = Computer::new(S4_OWN, 3);
        assert_eq!(on.seats, vec![(1, None), (2, None), (2, Some(hard))]);
        let other = (1, Some(Computer::new("other", 1)));
        assert_eq!(seat_from_json(&seat_to_json(&other)), other);
        assert_eq!((on.resources, on.tribe, on.humans, on.save), (3, Some(1), 2, None));
        assert!(online_from_json(&Value::Null, None).is_none());
    }

    #[test]
    fn launch_roundtrip() {
        crate::test_platform();
        let data = std::env::temp_dir().join(format!("s4-warp-{}", std::process::id()));
        std::fs::create_dir_all(data.join("Map/User")).unwrap();
        let map = data.join("Map/User/a.map");
        std::fs::write(&map, b"x").unwrap();
        let l = Launch {
            map: map.clone(),
            difficulty: 1,
            slots: Some(vec![wusel_game::script::Slot { team: 1, kind: 1 }]),
            tribes: vec![2],
            start_resources: Some(3),
            mode: Some(1),
            views: Vec::new(),
            changes: wusel_match::Changes([("woodcutter.cost.boards".to_owned(), 3)].into()),
        };
        let mut v = launch_json(&l);
        v["map"] = json!(map_ref(&map, Some(&data)));
        assert_eq!(v["map"], "Map/User/a.map");
        let back = launch_from_json(&v, &data).unwrap();
        assert_eq!(back.map, map);
        assert_eq!(back.tribes, vec![2]);
        assert_eq!(back.changes, l.changes);
        assert_eq!(back.slots.unwrap()[0].kind, 1);
        assert_eq!((back.difficulty, back.start_resources, back.mode), (1, Some(3), Some(1)));
        std::fs::remove_dir_all(&data).ok();
    }

    #[test]
    fn party_devices_follow_the_seats() {
        crate::test_platform();
        let party = r#"[{"account":"a1","device":"pad:0300d3a45e0400008e02000014010000#0","seat":1},
                        {"account":"primary","device":"keyboard","seat":0},
                        {"account":"","device":"pad:0300d3a45e0400008e02000014010000#1","seat":3}]"#;
        let l = WarpLaunch::from_args::<&str>(&[]).with_party(Some(party));
        // seat order, the GUID canonical (name CRC zeroed), an unknown seat empty
        assert_eq!(
            party_devices_of(&l),
            vec!["keyboard", "pad:030000005e0400008e02000014010000#0", "", "pad:030000005e0400008e02000014010000#1"]
        );
        assert_eq!(party_devices_of(&WarpLaunch::from_args::<&str>(&[])), Vec::<String>::new());
    }
}

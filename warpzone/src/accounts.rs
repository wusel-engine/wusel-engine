//! The Warpzone account this machine plays with (warpzone-game.md §6):
//! one player, one account. Chosen in the setup screens' account row; the
//! launcher's `--warpzone-players` wins at start. Without either it is the
//! machine's current player (`<home>/accounts/active`, set by the
//! launcher's player switch), else the primary account.
//!
//! Each account has its own save data (Warpzone integration, "Accounts per
//! seat"): savegames, campaign progress and the game's options live in
//! `<home>/saves/<save id>/<game id>/` (`save_dir`), the save id being the
//! first 16 hex digits of the account's key on this machine — the same
//! directory `wz_accounts_save_dir` gives every other Warpzone program.
//! Display, volumes and language stay the machine's (`paths::user_dir`).

use anyhow::Context;
use std::path::PathBuf;
use std::sync::Mutex;
use warpzone_core::accounts::{Accounts, PRIMARY};
use warpzone_kit::accounts::AccountStore;
use warpzone_kit::core_store::HomeAccounts;

/// The account in play (decided once, changed by `switch`).
static CURRENT: Mutex<Option<String>> = Mutex::new(None);
/// Bumped on every account switch (main.rs restarts the sync then).
static GENERATION: Mutex<u32> = Mutex::new(0);

fn home() -> PathBuf {
    warpzone_core::paths::home()
}

/// The machine's current player as the launcher left it.
fn active_file() -> PathBuf {
    home().join("accounts").join("active")
}

fn known(id: &str) -> bool {
    id == PRIMARY || Accounts::open().get(id).is_ok()
}

/// The account settings.cfg of an older version named (`account = …`).
fn legacy_choice() -> Option<String> {
    let t = std::fs::read_to_string(wusel_engine::paths::user_dir().join("settings.cfg")).ok()?;
    t.lines()
        .filter_map(|l| l.trim().strip_prefix("account"))
        .filter_map(|r| r.trim_start().strip_prefix('='))
        .map(|v| v.trim().to_string())
        .find(|v| !v.is_empty())
}

fn decide() -> String {
    if let Some(p) = crate::warp::launch().players.first() {
        return p.clone();
    }
    let active = std::fs::read_to_string(active_file())
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty() && known(s));
    if let Some(a) = active {
        return a;
    }
    // chosen in an older version: the machine's current player from now on
    // (settings.cfg no longer keeps it)
    match legacy_choice().filter(|s| known(s)) {
        Some(l) => {
            set_active(&l);
            l
        }
        None => PRIMARY.to_string(),
    }
}

/// The local account id (`primary` or 8 hex digits).
pub fn current() -> String {
    CURRENT.lock().unwrap().get_or_insert_with(decide).clone()
}

/// How many times the account changed in this run.
pub fn generation() -> u32 {
    *GENERATION.lock().unwrap()
}

/// Make `id` the machine's current player (the launcher and the next game
/// follow it), as `wz_accounts_set_active` does.
fn set_active(id: &str) {
    let f = active_file();
    if std::fs::read_to_string(&f).ok().as_deref() == Some(id) {
        return;
    }
    if let Err(e) = wusel_files::replace(&f, id.as_bytes()) {
        log::info!("account: writing {}: {e}", f.display());
    }
}

/// The launcher picked the player (`--warpzone-players`): it is the
/// machine's current player from now on, also on later starts without the
/// argument.
pub fn remember_launcher_choice() {
    let id = current();
    if crate::warp::launch().players.first().is_some() {
        set_active(&id);
    }
}

/// Seat 1 picked another account: everything is already on disk in the
/// old account's directory (settings and saves are written at once), so
/// switch and load everything from the new one.
pub fn switch(id: &str) {
    if current() == id {
        return;
    }
    log::info!("account: switching to {id} (saves in {})", save_dir_of(id).map(|d| d.display().to_string()).unwrap_or_default());
    *CURRENT.lock().unwrap() = Some(id.to_string());
    *GENERATION.lock().unwrap() += 1;
    set_active(id);
    adopt_legacy(id);
    tell_others();
    wusel_engine::settings::reload();
}

/// The build without Warpzone shows the current player's savegames, too: it learns here where
/// they are. Those of the other accounts are nobody else's business.
pub fn tell_others() {
    if let Some(folder) = save_dir_of(&current()) {
        wusel_engine::neighbours::tell("Warpzone", &folder);
    }
}

/// All accounts on this machine, and the one in play; the original game's
/// rules know none.
pub fn on_this_machine() -> Option<wusel_engine::platform::Accounts> {
    if wusel_engine::vanilla() {
        return None;
    }
    let (all, now) = (HomeAccounts::open().accounts(), current());
    let names = all.iter().map(|a| if a.name.is_empty() { display_name(&a.id) } else { a.name.clone() }).collect();
    let at = all.iter().position(|a| a.id == now)?;
    Some(wusel_engine::platform::Accounts { names, at, sync: crate::cloud::is_on() })
}

/// Another account plays from now on. A code asks the server.
pub fn sign_in(to: wusel_engine::platform::ToAccount) -> anyhow::Result<()> {
    use wusel_engine::platform::ToAccount as To;
    let mut store = HomeAccounts::open();
    let a = match to {
        To::Number(n) => store.accounts().into_iter().nth(n).context("no such account")?,
        To::New(name) => store.create(name.trim())?,
        To::Link(code) => store.link(code.trim())?,
    };
    store.touch(&a.id);
    switch(&a.id);
    crate::wz::set_account(Some(a.id));
    Ok(())
}

/// An account's save id: the first 16 hex digits of its key.
fn save_id(id: &str) -> Option<String> {
    let key = Accounts::open().identity(id).ok()?.public_hex();
    Some(key.get(..16)?.to_string())
}

fn save_dir_of(id: &str) -> Option<PathBuf> {
    let d = home().join("saves").join(save_id(id)?).join(crate::wz::GAME_ID);
    std::fs::create_dir_all(&d).ok()?;
    Some(d)
}

/// The current account's save directory (created). Falls back to the old
/// shared user directory when the account's key cannot be read.
pub fn save_dir() -> PathBuf {
    let id = current();
    static ADOPTED: Mutex<bool> = Mutex::new(false);
    if !std::mem::replace(&mut *ADOPTED.lock().unwrap(), true) {
        adopt_legacy(&id);
    }
    save_dir_of(&id).unwrap_or_else(|| {
        log::warn!("account {id}: no save directory, using the shared one");
        wusel_engine::paths::user_dir()
    })
}

/// Saves of versions before per-account data (one folder for everybody):
/// the first account that asks gets a copy, once — the marker
/// `<home>/saves/.legacy/<game id>` (as `wz_accounts_adopt_legacy_saves`).
fn adopt_legacy(id: &str) {
    let marker = home().join("saves").join(".legacy").join(crate::wz::GAME_ID);
    if marker.exists() {
        return;
    }
    let (Some(sid), Some(dir)) = (save_id(id), save_dir_of(id)) else { return };
    let old = wusel_engine::paths::user_dir();
    let mut copied = 0;
    if old == home() {
        // everything in one portable folder: `saves` holds the accounts' folders, too
        copied += copy_files(&old.join("saves"), &dir.join("saves"));
        copied += copy_files(&old.join("saves/network"), &dir.join("saves/network"));
    } else if old.join("saves").is_dir() {
        copied += copy_tree(&old.join("saves"), &dir.join("saves"));
    }
    let same = ["progress.cfg", "campaigns.json", "widelands-scenarios.json"].map(|n| (n, n));
    for (from, to) in same.into_iter().chain([("settings.cfg", "options.cfg")]) {
        let (f, t) = (old.join(from), dir.join(to));
        if f.is_file() && !t.exists() && copy(&f, &t) {
            copied += 1;
        }
    }
    if let Some(d) = marker.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    let _ = std::fs::write(&marker, &sid);
    log::info!("account {id}: adopted {copied} files of the shared saves into {}", dir.display());
}

/// With its time: the lists are sorted by it (Windows keeps it by itself, others do not).
fn copy(from: &std::path::Path, to: &std::path::Path) -> bool {
    let there = std::fs::copy(from, to).is_ok();
    if there && let Ok(when) = std::fs::metadata(from).and_then(|m| m.modified()) {
        _ = std::fs::File::options().write(true).open(to).and_then(|f| f.set_modified(when));
    }
    there
}

/// Only the files that lie directly in the folder.
fn copy_files(from: &std::path::Path, to: &std::path::Path) -> usize {
    let files = std::fs::read_dir(from).into_iter().flatten().flatten().map(|e| e.path()).filter(|f| f.is_file());
    let one = |f: PathBuf| {
        let t = to.join(f.file_name()?);
        std::fs::create_dir_all(to).ok()?;
        (!t.exists() && copy(&f, &t)).then_some(())
    };
    files.filter_map(one).count()
}

fn copy_tree(from: &std::path::Path, to: &std::path::Path) -> usize {
    let _ = std::fs::create_dir_all(to);
    let mut n = 0;
    for e in std::fs::read_dir(from).into_iter().flatten().flatten() {
        let (f, t) = (e.path(), to.join(e.file_name()));
        if f.is_dir() {
            n += copy_tree(&f, &t);
        } else if !t.exists() && copy(&f, &t) {
            n += 1;
        }
    }
    n
}

/// An account's name to show (its id when it has none).
pub fn display_name(id: &str) -> String {
    Accounts::open()
        .get(id)
        .map(|a| a.display_name().to_string())
        .ok()
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| "Player".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One portable folder for Warpzone and for us.
    #[test]
    fn only_our_own_savegames_are_adopted() {
        let tmp = std::env::temp_dir().join(format!("wusel-adopt-{}", std::process::id()));
        let of_account = tmp.join("saves/0123/wusel-engine/saves");
        std::fs::create_dir_all(&of_account).unwrap();
        std::fs::write(tmp.join("saves/old.s4save"), b"x").unwrap();
        let long_ago = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_000_000_000);
        std::fs::File::options().write(true).open(tmp.join("saves/old.s4save")).unwrap().set_modified(long_ago).unwrap();
        assert_eq!(copy_files(&tmp.join("saves"), &of_account), 1);
        assert_eq!(std::fs::metadata(of_account.join("old.s4save")).unwrap().modified().unwrap(), long_ago);
        assert_eq!(copy_files(&tmp.join("saves"), &of_account), 0, "once");
        assert_eq!(copy_files(&tmp.join("saves/network"), &of_account), 0);
        assert_eq!(std::fs::read_dir(&of_account).unwrap().count(), 1);
        std::fs::remove_dir_all(&tmp).unwrap();
    }

    /// Two accounts on one machine: the shared saves of an older version go
    /// to the first one, each keeps its own options, progress and saves,
    /// and switching switches all of it; machine settings stay shared.
    #[test]
    fn save_data_per_account() {
        const HOMES: &str = "WUSEL_TEST_HOMES";
        let Some(tmp) = std::env::var_os(HOMES).map(std::path::PathBuf::from) else {
            // Settings and homes belong to the whole process, and other tests
            // read them too: this one runs in a process of its own.
            let tmp = std::env::temp_dir().join(format!("wusel-accounts-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&tmp);
            let run = std::process::Command::new(std::env::current_exe().unwrap())
                .args(["accounts::tests::save_data_per_account", "--exact", "--nocapture"])
                .env(HOMES, &tmp)
                .env("WARPZONE_HOME", tmp.join("wz"))
                .env("WUSEL_HOME", tmp.join("s4"))
                .output()
                .unwrap();
            let _ = std::fs::remove_dir_all(&tmp);
            let text = String::from_utf8_lossy(&run.stdout) + String::from_utf8_lossy(&run.stderr);
            assert!(run.status.success() && text.contains("1 passed"), "{text}");
            return;
        };
        crate::test_platform();
        let (wz, s4) = (tmp.join("wz"), tmp.join("s4"));
        // an older version's shared data
        std::fs::create_dir_all(s4.join("saves/network")).unwrap();
        std::fs::write(s4.join("saves/old.s4save"), b"x").unwrap();
        std::fs::write(s4.join("saves/network/q.s4mp"), b"y").unwrap();
        std::fs::write(s4.join("progress.cfg"), "won = co_r01\n").unwrap();
        std::fs::write(s4.join("campaigns.json"), "{}").unwrap();
        std::fs::write(s4.join("settings.cfg"), "language = 1\nfx_volume = 33\nautosave_minutes = 7\n").unwrap();
        let robin = Accounts::at(&wz).create("Robin").unwrap().id;

        assert_eq!(current(), PRIMARY);
        let a = save_dir();
        let key = Accounts::at(&wz).identity(PRIMARY).unwrap().public_hex();
        assert_eq!(a, wz.join("saves").join(&key[..16]).join("wusel-engine"));
        assert!(a.join("saves/old.s4save").is_file() && a.join("saves/network/q.s4mp").is_file());
        assert!(wusel_engine::campaign::Progress::load().won.contains("co_r01"));
        assert!(a.join("campaigns.json").is_file(), "how far somebody is in the campaigns comes along");
        wusel_engine::settings::reload();
        let s = wusel_engine::settings::get();
        assert_eq!((s.language, s.fx, s.autosave_minutes), (1, Some(33), 7));
        wusel_engine::settings::update(|s| {
            s.autosave_minutes = 20;
            s.fx = Some(50);
        });

        switch(&robin);
        assert_eq!(current(), robin);
        assert_eq!(std::fs::read_to_string(wz.join("accounts/active")).unwrap(), robin);
        let b = save_dir();
        assert_ne!(a, b);
        // the build without Warpzone learns whose savegames it can show: only those of who plays now
        let told = || wusel_engine::neighbours::told().into_iter().map(|n| n.folder).collect::<Vec<_>>();
        assert_eq!(told(), [b.clone()]);
        assert!(!b.join("saves/old.s4save").exists(), "legacy saves are adopted once");
        assert!(wusel_engine::campaign::Progress::load().won.is_empty());
        let s = wusel_engine::settings::get();
        assert_eq!((s.language, s.fx, s.autosave_minutes), (1, Some(50), 10));
        wusel_engine::settings::update(|s| s.autosave_minutes = 3);

        switch(PRIMARY);
        assert_eq!(told(), [a.clone()]);
        assert_eq!(wusel_engine::settings::get().autosave_minutes, 20);
        assert!(wusel_engine::paths::saves_dir().join("old.s4save").is_file());
        switch(&robin);
        assert_eq!(wusel_engine::settings::get().autosave_minutes, 3);
        assert_eq!(generation(), 3);
        let _ = std::fs::remove_dir_all(&tmp);
    }
}

//! Progress and settings follow the player's Warpzone account
//! (warpzone-game.md §6, `warpzone_kit::sync`). While the main menu comes
//! up the account's sync data is fetched; newer remote settings are taken
//! after asking (or always, when the player chose "always" once). Campaign
//! progress only grows, so local and remote are merged and nothing is lost.
//! On quit, changed progress is uploaded (after asking, or always).
//! Offline nothing is lost either: the account's journal uploads later.
//!
//! Synced keys of this game (`wz::GAME_ID`): `progress` (won campaign maps, sorted
//! map stems) and `settings` (`Settings::portable`: language, tooltips,
//! messages, autosave, difficulty, videos — not the display or volumes,
//! which belong to the machine).

use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use warpzone_kit::sync::{Answer, FlowEvent, LocalSave, Prompt, SaveInfo, SyncFlow};

/// Savegames written since the last offer (`saved`): offered for upload
/// when the player leaves the game.
static SESSION_SAVES: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());

/// A single-player savegame was written.
pub fn saved(path: &Path) {
    let mut v = SESSION_SAVES.lock().unwrap();
    if !v.iter().any(|p| p == path) {
        v.push(path.to_path_buf());
    }
}

/// The blob name of a save (the server allows `A-Za-z0-9._-`, 64 bytes).
fn blob_name(path: &Path) -> String {
    let stem = wusel_engine::savegame::display_name(path);
    let clean: String = stem
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' })
        .take(50)
        .collect();
    format!("save-{clean}.s4save")
}

fn local_save(path: &Path) -> Option<LocalSave> {
    let meta = std::fs::metadata(path).ok()?;
    let updated_at = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_secs() as i64);
    Some(LocalSave {
        info: SaveInfo {
            name: blob_name(path),
            title: wusel_engine::savegame::display_name(path),
            updated_at,
            playtime: None,
            progress: None,
            size: meta.len(),
        },
        path: path.to_path_buf(),
    })
}

pub struct Cloud {
    flow: SyncFlow,
    store: warpzone_core::sync::Store,
    quitting: bool,
    /// A downloaded cloud save to load (taken by `take_download`).
    downloaded: Option<PathBuf>,
}

static ON: AtomicBool = AtomicBool::new(false);

/// The account in play has its savegames and progress on all machines.
pub fn is_on() -> bool {
    ON.load(Ordering::Relaxed)
}

fn enabled() -> bool {
    // vanilla mode: no sync prompts (the original has no accounts)
    // (nor does a start with files of its own tell the account about them)
    !crate::warp::vanilla()
        && !wusel_engine::fresh::is_clean()
        && std::env::var_os("WUSEL_NO_WARP").is_none()
        && !std::env::args().any(|a| a == "--shot" || a == "--headless")
}

impl Cloud {
    /// Start fetching the current account's sync data.
    pub fn start() -> Option<Cloud> {
        let cloud = Self::fetch();
        ON.store(cloud.is_some(), Ordering::Relaxed);
        cloud
    }

    fn fetch() -> Option<Cloud> {
        if !enabled() {
            return None;
        }
        let id = crate::accounts::current();
        let home = warpzone_kit::core_store::HomeAccounts::open();
        // accounts made offline claim their names now that we may be online
        let (accounts, server) = (home.accounts.clone(), home.server.clone());
        std::thread::spawn(move || {
            for (id, r) in accounts.reconcile(&server) {
                match r {
                    Ok(o) => log::info!("account {id}: {o:?}"),
                    Err(e) => log::info!("account {id}: {e}"),
                }
            }
        });
        let backend = match home.sync(&id, crate::wz::GAME_ID) {
            Ok(b) => b,
            Err(e) => {
                log::info!("sync: {e}");
                return None;
            }
        };
        let store = home.accounts.sync(&id, crate::wz::GAME_ID).ok()?;
        let mut flow = SyncFlow::new(Box::new(backend), &crate::accounts::display_name(&id));
        flow.start_loading();
        Some(Cloud { flow, store, quitting: false, downloaded: None })
    }

    /// The question to show now.
    pub fn prompt(&self) -> Option<&Prompt> {
        self.flow.prompt()
    }

    pub fn answer(&mut self, a: Answer) {
        self.flow.answer(a);
    }

    /// Every frame. True when the settings or progress changed (redraw the
    /// menu's texts).
    pub fn poll(&mut self) -> bool {
        let mut changed = false;
        for e in self.flow.poll() {
            match e {
                FlowEvent::Ready { offline, replaced } => {
                    log::info!("sync: ready (offline {offline}, remote taken {replaced})");
                    changed |= self.merge(replaced);
                }
                FlowEvent::Error(m) => log::info!("sync: {m}"),
                FlowEvent::SaveDownloaded { name, path } => {
                    log::info!("sync: downloaded {name}");
                    self.downloaded = keep_download(&name, &path, &self.cloud_saves());
                }
                FlowEvent::Done => log::info!("sync: done"),
                _ => {}
            }
        }
        changed
    }

    /// After loading: take the remote settings if chosen, merge progress,
    /// and put what this machine has into the account.
    fn merge(&mut self, replaced: bool) -> bool {
        let mut changed = false;
        if replaced {
            if let Some(v) = self.get("settings") {
                wusel_engine::settings::update(|s| s.apply_portable(&v));
                changed = true;
            }
        }
        if let Some(Value::Array(won)) = self.get("progress") {
            let mut p = wusel_engine::campaign::Progress::load();
            let before = p.won.len();
            p.won.extend(won.iter().filter_map(|w| w.as_str()).map(|w| w.to_ascii_lowercase()));
            if p.won.len() != before {
                p.save();
                changed = true;
            }
        }
        self.publish();
        changed
    }

    fn get(&self, key: &str) -> Option<Value> {
        self.store.get(key).ok().flatten()
    }

    fn put(&self, key: &str, v: Value) {
        if self.get(key).as_ref() != Some(&v) {
            if let Err(e) = self.store.set(key, v) {
                log::info!("sync: {key}: {e}");
            }
        }
    }

    /// This machine's progress and settings into the account, as local
    /// changes: quitting asks whether to upload them (or does, "always").
    pub fn publish(&self) {
        let won: Vec<String> = wusel_engine::campaign::Progress::load().won.into_iter().collect();
        self.put("progress", json!(won));
        self.put("settings", wusel_engine::settings::get().portable());
    }

    /// The player quits: upload (or ask). Poll until `done`.
    pub fn quit(&mut self) {
        if !self.quitting {
            self.quitting = true;
            if self.flow.ready() {
                self.publish();
            }
            self.flow.quit();
            log::info!(
                "sync: quit (local changes {:?}, now {:?})",
                self.store.has_local_changes().ok(),
                self.flow.state()
            );
        }
    }

    /// After a game: offer the savegames written during it for upload.
    pub fn offer_session_saves(&mut self) {
        let paths = std::mem::take(&mut *SESSION_SAVES.lock().unwrap());
        let saves: Vec<LocalSave> = paths.iter().filter_map(|p| local_save(p)).collect();
        if !saves.is_empty() && self.flow.ready() {
            self.flow.offer_saves(saves);
        }
    }

    /// Savegames in the account that are not on this machine.
    pub fn cloud_saves(&self) -> Vec<SaveInfo> {
        let local: Vec<String> = wusel_engine::spmenu::list_saves().iter().map(|s| blob_name(&s.path)).collect();
        self.flow.cloud_saves().into_iter().filter(|s| !local.contains(&s.name)).collect()
    }

    /// Fetch a cloud save; `take_download` has it once it is here.
    pub fn download(&mut self, name: &str) {
        self.flow.download_save(name);
    }

    pub fn take_download(&mut self) -> Option<PathBuf> {
        self.downloaded.take()
    }

    pub fn done(&self) -> bool {
        self.flow.done()
    }
}

/// A downloaded save goes into the saves folder under its title.
fn keep_download(name: &str, path: &Path, list: &[SaveInfo]) -> Option<PathBuf> {
    let title = list
        .iter()
        .find(|s| s.name == name)
        .map_or_else(|| name.trim_start_matches("save-").trim_end_matches(".s4save").to_string(), |s| s.title.clone());
    let dest = wusel_engine::savegame::path_for(&title);
    if let Some(d) = dest.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    match std::fs::copy(path, &dest) {
        Ok(_) => Some(dest),
        Err(e) => {
            log::warn!("cloud save {name}: {e}");
            None
        }
    }
}

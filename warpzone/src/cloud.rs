//! The player's savegames and progress in their Warpzone account as well: a switch of the account
//! page, off until somebody turns it on (`keep`). Nobody is ever asked about it. It is the account's
//! own (`_wz.prefs`), so all machines of the player follow it, and whoever once said "always" to the
//! question of earlier versions has it on.
//!
//! On: after a game the savegames written during it go there, and what is there of campaigns and
//! options is united with this machine's at the start. Campaign progress only grows, of the options
//! the ones changed last count. All of it happens in the background; offline nothing is lost, the
//! account's journal sends it later. Off: nothing is sent and nothing taken, but the savegames that
//! are in the account stay in the list of savegames until the player deletes them (`forget`). What
//! was played last goes the same way (`last_game.rs`).
//!
//! Synced keys of this game (`wz::GAME_ID`): `progress` (won campaign maps, sorted
//! map stems), `settings` (`Settings::portable`: language, tooltips,
//! messages, autosave, difficulty, videos — not the display or volumes,
//! which belong to the machine) and `key/<match>` for each secret match
//! (`wusel_engine::keyring`): what this player needs to open its savegame. These
//! go there at once: a phone may be empty before the match is over.

use anyhow::Context;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant, UNIX_EPOCH};
use warpzone_core::sync::{Choice, SaveInfo, Store};
use warpzone_kit::core_store::HomeAccounts;
use warpzone_kit::sync::{Answer, FlowEvent, SyncFlow};
use warpzone_protocol::sync::{Ask, BlobMeta, Prefs};
use wusel_engine::keyring::{self, Known};
use wusel_engine::platform::RemoteSave;
use wusel_engine::savegame;

const PROGRESS: &str = "progress";
const SETTINGS: &str = "settings";
/// With the number of a match behind it.
const KEY: &str = "key/";

/// Something new is known of a secret match.
static KEY_CAME: AtomicBool = AtomicBool::new(false);

/// The player has got the key of a secret match.
pub fn key_came() {
    KEY_CAME.store(true, Ordering::Relaxed);
}

/// Savegames written since the last time some were sent.
static SESSION_SAVES: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());

/// A single-player savegame was written.
pub fn saved(path: &Path) {
    let mut v = SESSION_SAVES.lock().unwrap();
    if !v.iter().any(|p| p == path) {
        v.push(path.to_path_buf());
    }
}

/// The file's name as the server allows it (`A-Za-z0-9._-`, 64 bytes).
fn plain(stem: &str, longest: usize) -> String {
    stem.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' }).take(longest).collect()
}

/// In the account savegames have the endings of 0.5.4854 and older: those releases look for them.
fn ending(path: &Path) -> &'static str {
    if savegame::is_match(path) { "wsave" } else { "s4save" }
}

/// A savegame's name in the account. Names that lose something get a number made of the whole name:
/// two in Russian letters would be the same row of `_`.
fn blob_name(path: &Path) -> String {
    let stem = path.file_stem().unwrap_or_default().to_string_lossy();
    let name = plain(&stem, 50);
    if name == stem {
        return format!("save-{name}.{}", ending(path));
    }
    let number = stem.bytes().fold(0x811c_9dc5_u32, |h, b| (h ^ u32::from(b)).wrapping_mul(0x0100_0193));
    format!("save-{}-{number:08x}.{}", plain(&stem, 41), ending(path))
}

/// The name that earlier versions gave it, whatever game it was of.
fn earlier_name(path: &Path) -> String {
    format!("save-{}.s4save", plain(&savegame::display_name(path), 50))
}

/// Where a savegame goes in the account: to its earlier self, if that is there.
fn place(path: &Path, there: &[SaveInfo]) -> String {
    let (title, end) = (savegame::display_name(path), format!(".{}", ending(path)));
    let same = |s: &&SaveInfo| s.meta.title.as_ref() == Some(&title) && s.name.ends_with(&end);
    match there.iter().find(same) {
        Some(s) if !savegame::is_unsaved(path) => s.name.clone(),
        _ => blob_name(path),
    }
}

/// When a file was written, in seconds since 1970.
pub(crate) fn written(path: &Path) -> i64 {
    let when = std::fs::metadata(path).and_then(|m| m.modified()).ok();
    when.and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs() as i64)
}

/// The player's own savegames on this machine, of all games.
pub(crate) fn own_saves() -> Vec<PathBuf> {
    let folder = wusel_engine::paths::saves_dir();
    savegame::rename_earlier(&folder);
    let files = std::fs::read_dir(folder).into_iter().flatten().flatten().map(|e| e.path());
    files.filter(|p| savegame::is_named(p) && !savegame::is_network(p)).collect()
}

/// Whether there can be such a switch at all.
fn possible() -> bool {
    // (the original has no accounts, nor does a start with files of its own tell the account about them)
    !crate::warp::vanilla() && !wusel_engine::fresh::is_clean() && std::env::var_os("WUSEL_NO_WARP").is_none()
}

fn enabled() -> bool {
    // (whoever only takes pictures or measures has nothing to send)
    possible() && !std::env::args().any(|a| ["--shot", "--headless", "--play"].contains(&a.as_str()))
}

pub(crate) fn is_on(store: &Store) -> bool {
    store.prefs().is_ok_and(|p| p.upload == Ask::Always)
}

/// The account in play.
pub(crate) fn own_store() -> anyhow::Result<(HomeAccounts, Store)> {
    let home = HomeAccounts::open();
    let store = home.accounts.sync(&crate::accounts::current(), crate::wz::GAME_ID)?;
    Ok((home, store))
}

/// What the account page shows: the switch, and whether the account had no room for something.
/// Nothing where there can be no such switch.
pub fn state() -> Option<(bool, bool)> {
    let store = possible().then(own_store)?.ok()?.1;
    let on = is_on(&store);
    let refused = on && store.saves().is_ok_and(|all| all.iter().any(|s| s.error.is_some()));
    Some((on, refused))
}

/// The switch. On: the newest savegame goes there at once, the others stay where they are.
pub fn keep(on: bool) -> anyhow::Result<()> {
    let store = own_store()?.1;
    // (what is new in the account is united with what is here, `Cloud::poll`: never just taken)
    store.set_prefs(Prefs { upload: if on { Ask::Always } else { Ask::Ask }, download: Ask::Ask })?;
    if on {
        if let Some(newest) = own_saves().into_iter().max_by_key(|p| written(p)) {
            saved(&newest);
        }
    } else {
        drop_waiting(&store)?;
    }
    // the rest is what happens at every start
    crate::accounts::begin_anew();
    Ok(())
}

/// What has not been sent yet never is.
fn drop_waiting(store: &Store) -> anyhow::Result<()> {
    SESSION_SAVES.lock().unwrap().clear();
    for s in store.saves()?.iter().filter(|s| s.local.is_some()) {
        store.delete_blob(&s.name, false)?;
    }
    Ok(())
}

/// Everything of this game that is in the account is deleted there, and the switch goes off. What
/// is on the player's machines stays.
pub fn forget() -> anyhow::Result<()> {
    let (home, store) = own_store()?;
    store.set_prefs(Prefs::default())?;
    drop_waiting(&store)?;
    // (whatever is just being sent would arrive afterwards)
    let begun = Instant::now();
    while is_sending() && begun.elapsed() < Duration::from_secs(30) {
        std::thread::sleep(Duration::from_millis(50));
    }
    let done = empty(&home, &store);
    crate::accounts::begin_anew();
    done.map_err(|e| anyhow::anyhow!(tr!("saves-not-deleted", error = &format!("{e:#}"))))
}

fn empty(home: &HomeAccounts, store: &Store) -> anyhow::Result<()> {
    let api = home.accounts.api(store.account(), &home.server)?;
    store.fetch(&api)?;
    store.resolve(Choice::UseRemote)?;
    for s in store.saves()? {
        store.delete_blob(&s.name, true)?;
    }
    for key in [PROGRESS, SETTINGS, warpzone_kit::sync::keys::WARP] {
        store.set_queued(key, Value::Null)?;
    }
    for key in of_matches(&store.entries()?).keys() {
        store.set_queued(&format!("{KEY}{key}"), Value::Null)?;
    }
    for _ in 0..20 {
        let r = store.flush(&api)?;
        if let Some(e) = r.error {
            anyhow::bail!(e);
        }
        if !r.busy {
            anyhow::ensure!(r.remaining == 0 && r.conflicts.is_empty(), "{} left", r.remaining + r.conflicts.len());
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(500));
    }
    anyhow::bail!("busy")
}

/// What the account knows of secret matches, by their numbers.
fn of_matches(all: &BTreeMap<String, Value>) -> BTreeMap<String, Known> {
    let known = |v: &Value| serde_json::from_value(v.clone()).unwrap_or_default();
    all.iter().filter_map(|(key, v)| Some((key.strip_prefix(KEY)?.to_string(), known(v)))).collect()
}

/// What is to be sent, and whether somebody is at it.
struct Post {
    next: Option<Store>,
    busy: bool,
}

static POST: Mutex<Post> = Mutex::new(Post { next: None, busy: false });

fn is_sending() -> bool {
    POST.lock().unwrap().busy
}

/// The new savegames and all other changes go to the account, on a thread of their own: a savegame
/// has several megabytes. One at a time.
fn send(store: &Store) {
    let mut post = POST.lock().unwrap();
    post.next = Some(store.clone());
    if !post.busy {
        post.busy = std::thread::Builder::new().name("savegames".into()).spawn(carry).is_ok();
    }
}

fn carry() {
    loop {
        let store = {
            let mut post = POST.lock().unwrap();
            let Some(store) = post.next.take() else {
                post.busy = false;
                return;
            };
            store
        };
        if let Err(e) = carry_one(&store) {
            log::info!("sync: {e:#}");
        }
    }
}

fn carry_one(store: &Store) -> anyhow::Result<()> {
    let home = HomeAccounts::open();
    let api = home.accounts.api(store.account(), &home.server)?;
    if !is_on(store) {
        // (only what takes something back is waiting there)
        store.flush(&api)?;
        return Ok(());
    }
    put_new(store)?;
    let r = store.upload(&api)?;
    // Another machine has written one of the same name: the later one counts. (Each keeps its own
    // file, and sees the other's if that is later: `Cloud::saves_elsewhere`.)
    let all = store.saves()?;
    let mut again = false;
    for s in all.iter().filter(|s| r.conflicts.contains(&s.name)) {
        if s.cloud.as_ref().is_some_and(|c| c.meta.updated_at >= s.meta.updated_at) {
            store.delete_blob(&s.name, false)?;
        } else {
            store.resolve_save(&api, &s.name, Choice::KeepLocal)?;
            again = true;
        }
    }
    if again {
        store.flush(&api)?;
    }
    log::info!("sync: sent {}, {} wait, refused {:?} {:?}", r.pushed, r.remaining, r.rejected, r.error);
    Ok(())
}

/// The new savegames into the account's journal.
fn put_new(store: &Store) -> anyhow::Result<()> {
    if store.account() != crate::accounts::current() {
        return Ok(());
    }
    let new = std::mem::take(&mut *SESSION_SAVES.lock().unwrap());
    // (somebody else may have played before)
    let folder = wusel_engine::paths::saves_dir();
    let there = store.saves()?;
    for p in new.iter().filter(|p| p.starts_with(&folder) && p.is_file()) {
        let meta = BlobMeta { title: Some(savegame::display_name(p)), updated_at: written(p), ..Default::default() };
        store.put_blob_file(&place(p, &there), p, meta).with_context(|| p.display().to_string())?;
    }
    Ok(())
}

pub struct Cloud {
    flow: SyncFlow,
    store: Store,
    /// The options as the account had them before this start.
    options: Option<Value>,
    quitting: bool,
    /// A downloaded cloud save to load (taken by `take_download`).
    downloaded: Option<PathBuf>,
}

impl Cloud {
    /// Start fetching the current account's sync data.
    pub fn start() -> Option<Cloud> {
        if !enabled() {
            return None;
        }
        let id = crate::accounts::current();
        let home = HomeAccounts::open();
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
        let store = backend.store.clone();
        let options = store.get(SETTINGS).ok().flatten();
        // (before the first request: that one sends what is waiting)
        crate::last_game::settle(&store, false);
        let mut flow = SyncFlow::new(Box::new(backend), &crate::accounts::display_name(&id));
        flow.start_loading();
        Some(Cloud { flow, store, options, quitting: false, downloaded: None })
    }

    /// Every frame.
    pub fn poll(&mut self) {
        for e in self.flow.poll() {
            match e {
                // Something else is in the account than here. That is nothing to ask about: with the
                // switch on, both are united; without it, the account's stays where it is.
                FlowEvent::Prompt(_) if is_on(&self.store) => {
                    if let Err(e) = self.take_theirs() {
                        log::info!("sync: {e}");
                    }
                    self.flow.answer(Answer::Yes);
                }
                FlowEvent::Ready { offline, .. } => {
                    log::info!("sync: ready (offline {offline})");
                    if crate::last_game::settle(&self.store, !offline) && !is_on(&self.store) {
                        send(&self.store);
                    }
                    self.unite();
                }
                FlowEvent::Error(m) => log::info!("sync: {m}"),
                FlowEvent::SaveDownloaded { name, path } => {
                    log::info!("sync: downloaded {name}");
                    self.downloaded = keep_download(&name, &path, &self.saves_elsewhere());
                }
                _ => {}
            }
        }
        if self.flow.ready() && KEY_CAME.swap(false, Ordering::Relaxed) && is_on(&self.store) && self.publish_keys() {
            send(&self.store);
        }
    }

    /// What two machines have written. Of what is united with this machine's afterwards nothing gets lost by taking the
    /// account's; of everything else the later one counts.
    fn take_theirs(&self) -> anyhow::Result<()> {
        let keys = of_matches(&self.store.entries()?).into_keys().map(|id| format!("{KEY}{id}"));
        for key in keys.chain([PROGRESS.to_string()]) {
            self.store.resolve_key(&key, Choice::UseRemote)?;
        }
        Ok(self.store.resolve(Choice::Newest)?)
    }

    /// The account has been read: its options if they are other ones than before, the campaigns of
    /// both, and what this machine has goes there.
    fn unite(&mut self) {
        if !is_on(&self.store) {
            return;
        }
        let options = self.get(SETTINGS);
        if let Some(v) = options.as_ref().filter(|_| options != self.options) {
            wusel_engine::settings::update(|s| s.apply_portable(v));
        }
        if let Some(Value::Array(won)) = self.get(PROGRESS) {
            let mut p = wusel_engine::campaign::Progress::load();
            let before = p.won.len();
            p.won.extend(won.iter().filter_map(|w| w.as_str()).map(|w| w.to_ascii_lowercase()));
            if p.won.len() != before {
                p.save();
            }
        }
        if self.is_current() {
            let ring = keyring::own();
            of_matches(&self.store.entries().unwrap_or_default()).into_iter().for_each(|(id, known)| ring.add(&id, known));
        }
        self.publish();
        send(&self.store);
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

    /// This machine's progress and options, to be sent. Only once the account has been read: a new
    /// machine's would be the latest.
    fn publish(&self) {
        if self.flow.ready() {
            let won: Vec<String> = wusel_engine::campaign::Progress::load().won.into_iter().collect();
            self.put(PROGRESS, json!(won));
            self.put(SETTINGS, wusel_engine::settings::get().portable());
            self.publish_keys();
        }
    }

    /// Nobody else has begun to play here in the meantime: the keys on this machine are those of the account.
    fn is_current(&self) -> bool {
        self.store.account() == crate::accounts::current()
    }

    /// The keys that this player has, as far as the account does not know them. `true`: there are some.
    fn publish_keys(&self) -> bool {
        if !self.is_current() {
            return false;
        }
        let there = of_matches(&self.store.entries().unwrap_or_default());
        let mut new = false;
        for (id, known) in keyring::own().all() {
            let before = there.get(&id).cloned().unwrap_or_default();
            let all = before.clone().and(known);
            if all != before {
                self.put(&format!("{KEY}{id}"), json!(all));
                new = true;
            }
        }
        new
    }

    /// A game is over, or the player quits: what is new goes to the account, if they want that.
    pub fn send_new(&self) {
        if is_on(&self.store) {
            self.publish();
            send(&self.store);
        } else {
            SESSION_SAVES.lock().unwrap().clear();
        }
    }

    /// The player quits. Poll until `done`.
    pub fn quit(&mut self) {
        if !std::mem::replace(&mut self.quitting, true) {
            self.send_new();
        }
    }

    pub fn done(&self) -> bool {
        self.quitting && !is_sending()
    }

    /// Savegames in the account that are not on this machine, or older here.
    pub fn saves_elsewhere(&self) -> Vec<RemoteSave> {
        let mut all = self.store.saves().unwrap_or_default();
        // (asked every few seconds, and most have nothing there)
        for own in if all.is_empty() { Vec::new() } else { own_saves() } {
            let (now, earlier, title) = (place(&own, &all), earlier_name(&own), savegame::display_name(&own));
            let same = |s: &SaveInfo| s.name == now || (s.name == earlier && s.meta.title.as_ref() == Some(&title));
            all.retain(|s| !same(s) || s.cloud.as_ref().is_some_and(|c| c.meta.updated_at > written(&own)));
        }
        let remote = |s: SaveInfo| {
            let c = s.cloud?;
            Some(RemoteSave { title: c.meta.title.unwrap_or_else(|| s.name.clone()), name: s.name, updated_at: c.meta.updated_at })
        };
        all.into_iter().filter_map(remote).collect()
    }

    /// Fetch a cloud save; `take_download` has it once it is here.
    pub fn download(&mut self, name: &str) {
        self.flow.download_save(name);
    }

    pub fn take_download(&mut self) -> Option<PathBuf> {
        self.downloaded.take()
    }
}

/// A downloaded save goes into the saves folder under its title. What has that name here stays.
fn keep_download(name: &str, path: &Path, list: &[RemoteSave]) -> Option<PathBuf> {
    let ending = ending(path);
    let title = list.iter().find(|s| s.name == name).map_or_else(
        || name.trim_start_matches("save-").trim_end_matches(&format!(".{ending}")).to_string(),
        |s| s.title.clone(),
    );
    let free = |n: u32| savegame::path_for(&if n == 1 { title.clone() } else { format!("{title} ({n})") });
    let dest = (1..100).map(free).find(|p| !p.exists())?;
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

#[cfg(test)]
mod tests {
    use super::*;
    use wusel_engine::platform::Keeps;
    use wusel_net::keys::Secret;

    /// `None`: this process only started the one that does the test (`accounts::tests::alone_in`).
    fn begun(name: &str) -> Option<Store> {
        // (nobody listens there: all of it works offline)
        crate::accounts::tests::alone_in("cloud", name, &[("WARPZONE_LAUNCHED", "1"), ("WARPZONE_SERVER", "http://127.0.0.1:9")])?;
        crate::test_platform();
        Some(own_store().unwrap().1)
    }

    fn write(name: &str) -> PathBuf {
        let path = wusel_engine::paths::saves_dir().join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, name).unwrap();
        path
    }

    fn waiting(store: &Store) -> Vec<String> {
        store.saves().unwrap().into_iter().filter(|s| s.local.is_some()).filter_map(|s| s.meta.title).collect()
    }

    fn keeps() -> Option<Keeps> {
        wusel_engine::platform::get().accounts().unwrap().keeps
    }

    fn sent() {
        let begun = Instant::now();
        while is_sending() {
            assert!(begun.elapsed() < Duration::from_secs(60), "still sending");
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    /// Off from the beginning: savegames would leave the machine of somebody who never said yes. The
    /// switch would be useless if it forgot itself, or sent what was written while it was off.
    #[test]
    fn a_switch_and_no_question() {
        let Some(store) = begun("a_switch_and_no_question") else { return };
        assert_eq!(keeps(), Some(Keeps { on: false, full: false }));
        let cloud = Cloud::start().unwrap();
        saved(&write("first.wuselsave"));
        cloud.send_new();
        sent();
        assert!(waiting(&store).is_empty() && SESSION_SAVES.lock().unwrap().is_empty());

        let p = wusel_engine::platform::get();
        p.keep_saves(true).unwrap();
        assert_eq!(keeps(), Some(Keeps { on: true, full: false }));
        assert!(is_on(&own_store().unwrap().1), "it is kept with the account");
        saved(&write("second.wuselsave"));
        cloud.send_new();
        sent();
        let mut all = waiting(&store);
        all.sort();
        assert_eq!(all, ["first", "second"], "the newest one and the one written since");

        p.keep_saves(false).unwrap();
        assert!(!is_on(&store) && waiting(&store).is_empty(), "what was not sent yet stays here");
        assert!(own_saves().len() == 2, "the files stay");
        // deleting needs the server: it says so, and is off all the same
        p.keep_saves(true).unwrap();
        assert!(p.forget_saves().is_err() && !is_on(&store));
    }

    /// Whoever once answered "always" goes on without doing anything; "ask me" is "no" now.
    #[test]
    fn an_earlier_answer_counts() {
        let Some(store) = begun("an_earlier_answer_counts") else { return };
        for (upload, on) in [(Ask::Ask, false), (Ask::Always, true)] {
            store.set_prefs(Prefs { upload, download: Ask::Ask }).unwrap();
            assert_eq!(keeps(), Some(Keeps { on, full: false }));
        }
        let cloud = Cloud::start().unwrap();
        saved(&write("evening.wuselsave"));
        cloud.send_new();
        sent();
        assert_eq!(waiting(&store), ["evening"]);
    }

    /// Somebody plays a secret match on one machine and wants to go on on another one: their key has to be in the account
    /// as soon as they have it. Only if they keep such things there, and nothing of it stays there when they delete it all.
    #[test]
    fn keys_of_secret_matches_go_along() {
        let Some(store) = begun("keys_of_secret_matches_go_along") else { return };
        let read = || {
            let (mut cloud, begun) = (Cloud::start().unwrap(), Instant::now());
            while !cloud.flow.ready() {
                assert!(begun.elapsed() < Duration::from_secs(60), "the account is never read");
                cloud.poll();
                std::thread::sleep(Duration::from_millis(20));
            }
            cloud.poll();
            cloud
        };
        let secret = || Secret::new(vec![(1, vec![(1, "Ann".into())]), (2, vec![(2, "Cora".into())])]).unwrap();
        let known = || of_matches(&store.entries().unwrap());
        let first = secret();
        let id = first.lock.id.clone();
        keyring::own().follow(&first, &[2]);
        let mut cloud = read();
        cloud.poll();
        assert!(known().is_empty(), "nobody has said yes");

        keep(true).unwrap();
        cloud = read();
        assert_eq!(known(), keyring::own().all());
        assert_eq!(known()[&id].shares, [first.share(1).unwrap().clone()], "only that of their own team");
        // one that comes during a match does not wait for its end
        let second = secret();
        keyring::own().follow(&second, &[1]);
        cloud.poll();
        sent();
        assert_eq!(known().len(), 2);
        // another machine has none of them yet
        std::fs::remove_dir_all(wusel_engine::platform::get().save_dir().join(keyring::FOLDER)).unwrap();
        assert!(keyring::own().of(&id).all().is_empty());
        cloud.unite();
        sent();
        assert_eq!(keyring::own().all(), known());
        // (the server is not there: that is said, and it is done as soon as it is)
        assert!(forget().is_err());
    }

    /// Two savegames with one name in the account: the second would replace the first there.
    #[test]
    fn names_in_the_account() {
        let of = |name: &str| blob_name(Path::new(name));
        // (as earlier releases call them, which look for them there as well)
        assert_eq!(of("The_Bay-1.wuselsave"), "save-The_Bay-1.s4save");
        let all = ["Осень.s4save", "Весна.s4save", "Осень.wsave", "The Bay.s4save", "The_Bay.s4save"].map(of);
        assert_eq!(all.iter().collect::<std::collections::HashSet<_>>().len(), all.len(), "{all:?}");
        for name in all.into_iter().chain([of(&format!("{}.s4save", "ö".repeat(90)))]) {
            assert!(name.len() <= 64 && name.chars().all(|c| c.is_ascii_alphanumeric() || "._-".contains(c)), "{name}");
        }
    }
}

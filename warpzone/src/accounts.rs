//! The Warpzone account this machine plays with (warpzone-game.md §6):
//! one player, one account. Chosen in the setup screens' account row; the
//! launcher's `--warpzone-players` wins at start. Without either it is the
//! machine's current player (`<home>/accounts/active`, set by the
//! launcher's player switch), else the primary account.
//!
//! Each account has its own save data: savegames, campaign progress and the
//! game's options (`save_dir`). The first one who plays over Warpzone keeps
//! the engine's own folder (`paths::user_dir`), where all of that was before
//! they had an account: nothing moves, and nothing is there twice. It is
//! written down whose it is ([`Note`]). Everybody else on this machine has
//! `<home>/saves/<save id>/<game id>/`, the save id being the first 16 hex
//! digits of the account's key: the directory `wz_accounts_save_dir` gives
//! every other Warpzone program, and the one that everybody had in the builds
//! of Warpzone before version 4 (they stay there).
//! Display, volumes and language stay the machine's (`paths::user_dir`).
//!
//! Nothing in here may run before `contact::opened`: reading the list of
//! accounts already makes a key.

use anyhow::Context;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use warpzone_core::accounts::{Accounts, PRIMARY};
use warpzone_kit::accounts::AccountStore;
use warpzone_kit::core_store::HomeAccounts;
use wusel_catalog::Progress;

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

/// How many times the account or its switches changed in this run.
pub fn generation() -> u32 {
    *GENERATION.lock().unwrap()
}

/// The same account, but its switches are other ones: the sync starts anew.
pub fn begin_anew() {
    *GENERATION.lock().unwrap() += 1;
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
    use wusel_engine::platform::{Accounts, Keeps};
    let nameless = (!has_name()).then(|| (asks_again(), name_to_offer()));
    Some(Accounts { names, at, keeps: crate::cloud::state().map(|(on, full)| Keeps { on, full }), nameless })
}

/// Another account plays from now on. A code asks the server.
pub fn sign_in(to: wusel_engine::platform::ToAccount) -> anyhow::Result<()> {
    use wusel_engine::platform::ToAccount as To;
    let mut store = HomeAccounts::open();
    let a = match to {
        To::Number(n) => store.accounts().into_iter().nth(n).context("no such account")?,
        To::New(name) => store.create(name.trim())?,
        // (nobody has a name here yet: whatever they have played here so far is that account's)
        To::Link(code) if !has_name() && store.accounts().len() < 2 => {
            crate::contact::with_a_code(|| take_code(&code))?;
            return Ok(());
        }
        To::Link(code) => {
            let id = store.accounts.link(code.trim(), &store.server).map_err(why_no_code)?.id;
            store.accounts().into_iter().find(|a| a.id == id).context("no such account")?
        }
    };
    store.touch(&a.id);
    switch(&a.id);
    crate::wz::set_account(Some(a.id));
    Ok(())
}

/// The key of whoever plays here is one more of the account behind that code.
fn take_code(code: &str) -> anyhow::Result<()> {
    let (home, id) = (HomeAccounts::open(), current());
    if let Err(e) = home.accounts.api(&id, &home.server)?.link(code.trim()) {
        // (it has worked before, and only the answer was lost)
        let had = matches!(e, warpzone_core::Error::Api { status: 409, .. }) && claim().is_ok();
        anyhow::ensure!(had, why_no_code(e));
    }
    // (this only asks who that key is now)
    claim()?;
    save_dir_of(&id).context("no folder for the account")?;
    begin_anew();
    tell_others();
    Ok(())
}

/// A code with which another device gets this account, and how long it is good.
pub fn link_code() -> anyhow::Result<(String, std::time::Duration)> {
    // (a name chosen a moment ago may still be on its way there)
    claim()?;
    let home = HomeAccounts::open();
    let c = home.accounts.link_code(&current(), &home.server).map_err(why_no_code)?;
    Ok((c.code, std::time::Duration::from_secs(c.expires_in)))
}

/// What the server says is meant for programs. (And no code is in it: this goes into the log.)
fn why_no_code(e: warpzone_core::Error) -> anyhow::Error {
    use warpzone_core::Error::{Api, Network};
    log::info!("account: code: {e}");
    match e {
        Api { status: 400 | 404, .. } => anyhow::anyhow!("{}", tr!("code-unknown")),
        Api { status: 409, .. } => anyhow::anyhow!("{}", tr!("code-full")),
        Api { status: 429, .. } => anyhow::anyhow!("{}", tr!("code-often")),
        Network(_) => anyhow::anyhow!("{}", tr!("code-offline")),
        e => e.into(),
    }
}

/// An account's save id: the first 16 hex digits of its key.
fn save_id(id: &str) -> Option<String> {
    Some(save_id_of(&Accounts::open().identity(id).ok()?.public_hex())?.to_string())
}

fn save_id_of(key: &str) -> Option<&str> {
    key.get(..16)
}

/// What is written down in the engine's own folder.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Note {
    /// The save id of the account whose savegames and progress are in that folder.
    owner: Option<String>,
    /// The save id of the account that has got the progress of that folder, once ([`unite`]).
    united: Option<String>,
    #[serde(flatten)]
    other: BTreeMap<String, serde_json::Value>,
}

pub const NOTE: &str = "warpzone.json";
/// Warpzone's own things in a folder that holds everything, and those that lay in it by themselves
/// before version 4.
pub const FOLDER: &str = "warpzone";
pub const PRIVATE: [&str; 3] = [FOLDER, "identity.key", "accounts"];

impl Note {
    fn read(shared: &Path) -> Note {
        std::fs::read(shared.join(NOTE)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }

    fn write(&self, shared: &Path) {
        let all = serde_json::to_vec_pretty(self).unwrap_or_default();
        if let Err(e) = wusel_files::replace(&shared.join(NOTE), &all) {
            log::warn!("{NOTE}: {e}");
        }
    }
}

/// The builds of Warpzone before version 4 left it when they gave the first account a copy of what
/// was in the engine's own folder: its save id is in it.
fn marker(home: &Path) -> PathBuf {
    home.join("saves").join(".legacy").join(crate::wz::GAME_ID)
}

/// Somebody has played over Warpzone on this machine, with this program or an earlier one.
pub fn has_played() -> bool {
    Note::read(&wusel_engine::paths::user_dir()).owner.is_some() || marker(&home()).is_file()
}

/// The two places there are.
struct Homes {
    /// Warpzone's.
    home: PathBuf,
    /// The engine's.
    shared: PathBuf,
}

impl Homes {
    fn here() -> Homes {
        Homes { home: home(), shared: wusel_engine::paths::user_dir() }
    }

    fn apart(&self, save_id: &str) -> PathBuf {
        self.home.join("saves").join(save_id).join(crate::wz::GAME_ID)
    }

    /// The same account has another key from now on: what is in the engine's own folder stays its own.
    fn hand_on(&self, old: &str, new: &str) {
        let mut note = Note::read(&self.shared);
        let has_own = std::fs::read_dir(self.apart(new)).is_ok_and(|mut d| d.next().is_some());
        if note.owner.as_deref() == Some(old) && !has_own {
            note.owner = Some(new.to_string());
            note.write(&self.shared);
        }
    }

    /// Where the account with this save id has its data. `known`: those of all accounts here.
    fn of(&self, save_id: &str, known: &[String]) -> PathBuf {
        let (mut note, apart) = (Note::read(&self.shared), self.apart(save_id));
        let first = std::fs::read_to_string(marker(&self.home)).ok();
        let has_own = || std::fs::read_dir(&apart).is_ok_and(|mut d| d.next().is_some());
        let shared = match &note.owner {
            Some(o) if o == save_id => return self.shared.clone(),
            // Nobody has that key any more: the same people with another one. (An app of the launcher
            // gets the key of whoever plays now, and the others come back.)
            Some(o) => !cfg!(target_os = "android") && !known.contains(o) && !has_own(),
            None => first.is_none() && !has_own(),
        };
        if shared {
            log::info!("account: {save_id} has the folder {}", self.shared.display());
            note.owner = Some(save_id.to_string());
            note.write(&self.shared);
            return self.shared.clone();
        }
        if let Err(e) = std::fs::create_dir_all(&apart) {
            log::warn!("{}: {e}", apart.display());
        }
        if note.owner.is_none() && note.united.is_none() && first.as_deref().map(str::trim) == Some(save_id) {
            unite(&self.shared, &apart);
            note.united = Some(save_id.to_string());
            note.write(&self.shared);
        }
        apart
    }
}

/// The keys of one account: the one it had here, and the one it has now.
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
pub fn hand_on(old: &str, new: &str) {
    if let (Some(old), Some(new)) = (save_id_of(old), save_id_of(new)) {
        Homes::here().hand_on(old, new);
    }
}

/// People had two builds, one with Warpzone and one without, each with its own progress. From now
/// on there is one program, and it goes on with the account's folder `to`. Once it gets what was
/// won and loaded in the other one, and the options if it has none of its own; the savegames are in
/// the lists anyway (`Platform::neighbours`). Nothing is taken away from `from`, nor replaced in `to`.
fn unite(from: &Path, to: &Path) {
    log::info!("account: {} gets what is in {}, too", to.display(), from.display());
    let text = |folder: &Path, name: &str| std::fs::read_to_string(folder.join(name)).unwrap_or_default();
    let write = |name: &str, text: String| {
        if let Err(e) = wusel_files::replace(&to.join(name), text.as_bytes()) {
            log::warn!("{name}: {e}");
        }
    };
    const CAMPAIGNS: &str = "campaigns.json";
    if from.join(CAMPAIGNS).is_file() {
        let (mut all, _) = Progress::open(to);
        // (only looked at: the other one stays as it is)
        if let Ok(theirs) = Progress::parse(&text(from, CAMPAIGNS)) {
            all.merge(theirs);
            if let Err(e) = all.save(to) {
                log::warn!("{}: {e}", CAMPAIGNS);
            }
        }
    }
    const WON: &str = "progress.cfg";
    let (mine, theirs) = (text(to, WON), text(from, WON));
    let new: Vec<&str> = theirs.lines().filter(|l| l.starts_with("won = ") && !mine.lines().any(|m| m == *l)).collect();
    if !new.is_empty() {
        write(WON, format!("{}{}{}\n", mine, if mine.is_empty() || mine.ends_with('\n') { "" } else { "\n" }, new.join("\n")));
    }
    const KEPT: &str = "widelands-scenarios.json";
    let read = |folder| serde_json::from_str::<BTreeMap<String, serde_json::Value>>(&text(folder, KEPT)).unwrap_or_default();
    let (mine, mut all) = (read(to), read(from));
    all.extend(mine.clone());
    if all != mine {
        write(KEPT, serde_json::to_string_pretty(&all).unwrap_or_default());
    }
    // (an account that has options keeps them: a date says nothing about which ones somebody wants)
    const OPTIONS: &str = "options.cfg";
    if from.join(OPTIONS).is_file() && !to.join(OPTIONS).exists() {
        copy(&from.join(OPTIONS), &to.join(OPTIONS));
    }
    link_tree(&from.join("library"), &to.join("library"));
    // (the savegame of a secret match is no use without them)
    link_tree(&from.join(wusel_engine::keyring::FOLDER), &to.join(wusel_engine::keyring::FOLDER));
}

/// The same files under another name, where the disk can do that: they may be large.
fn link_tree(from: &Path, to: &Path) {
    for e in std::fs::read_dir(from).into_iter().flatten().flatten() {
        let (f, t) = (e.path(), to.join(e.file_name()));
        if f.is_dir() {
            link_tree(&f, &t);
        } else if !t.exists() && std::fs::create_dir_all(to).is_ok() && std::fs::hard_link(&f, &t).is_err() {
            copy(&f, &t);
        }
    }
}

/// Where the account has its data (made). It is looked for once in a run.
pub(crate) fn save_dir_of(id: &str) -> Option<PathBuf> {
    static FOUND: Mutex<BTreeMap<String, PathBuf>> = Mutex::new(BTreeMap::new());
    let mut found = FOUND.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(d) = found.get(id) {
        return Some(d.clone());
    }
    let all = Accounts::open().list().ok()?;
    let known: Vec<String> = all.iter().filter_map(|a| save_id_of(&a.public_key)).map(String::from).collect();
    let d = Homes::here().of(&save_id(id)?, &known);
    found.insert(id.into(), d.clone());
    Some(d)
}

/// The other folders with savegames of whoever plays now: of the builds before version 4.
pub fn earlier() -> Vec<PathBuf> {
    let (homes, id) = (Homes::here(), current());
    let Some(own) = save_id(&id) else { return Vec::new() };
    match Note::read(&homes.shared).owner {
        Some(o) if o == own => vec![homes.apart(&own)],
        // (somebody else's here; an app of the launcher does not know all of them)
        Some(_) if cfg!(target_os = "android") => Vec::new(),
        Some(o) if Accounts::open().list().is_ok_and(|l| l.iter().any(|a| save_id_of(&a.public_key) == Some(&o))) => Vec::new(),
        _ => vec![homes.shared],
    }
}

/// Everything of Warpzone's that this game needs, into a folder that will hold it all.
pub fn copy_along(to: &Path) -> std::io::Result<()> {
    let (from, to) = (home(), &to.join(FOLDER));
    if from == wusel_engine::paths::user_dir() || !has_played() {
        return Ok(());
    }
    let need = |done: bool, what: &str| done.then_some(()).ok_or_else(|| std::io::Error::other(format!("{what} could not be copied")));
    if from.join("identity.key").is_file() {
        std::fs::create_dir_all(to)?;
        need(copy(&from.join("identity.key"), &to.join("identity.key")), "identity.key")?;
    }
    copy_tree(&from.join("accounts"), &to.join("accounts"));
    for e in std::fs::read_dir(from.join("saves")).into_iter().flatten().flatten() {
        let ours = Path::new("saves").join(e.file_name()).join(crate::wz::GAME_ID);
        if from.join(&ours).is_dir() {
            copy_tree(&from.join(&ours), &to.join(&ours));
        } else if from.join(&ours).is_file() {
            // (the marker)
            std::fs::create_dir_all(to.join("saves").join(e.file_name()))?;
            copy(&from.join(&ours), &to.join(&ours));
        }
    }
    let replays = Path::new("replays").join(crate::wz::GAME_ID);
    copy_tree(&from.join(&replays), &to.join(&replays));
    Ok(())
}

/// The name under which the account in play is known already. Looks only if there is a list of
/// accounts: it makes none.
fn has_name() -> bool {
    home().join("accounts").join("index.json").is_file()
        && Accounts::open().get(&current()).is_ok_and(|a| a.username.is_some() || a.pending_name.is_some() && !a.name_conflict)
}

/// The name to offer to whoever is asked for one; `None`: they have one, or the launcher asks.
pub fn asks_name() -> Option<String> {
    (!crate::contact::by_launcher() && !has_name()).then(name_to_offer)
}

/// The computer's own name for them is often the real one, and the name there is seen by
/// everybody: only one that they have chosen for the game is offered.
fn name_to_offer() -> String {
    match refused() {
        Some(name) => with_number(&name, number_of(&name) + 1),
        None => fit_name(&std::env::var("WUSEL_NAME").unwrap_or_default()),
    }
}

/// The name that somebody wanted and that the server did not give them.
pub fn refused() -> Option<String> {
    if !home().join("accounts").join("index.json").is_file() {
        return None;
    }
    let a = Accounts::open().get(&current()).ok()?;
    a.pending_name.filter(|_| a.name_conflict && a.username.is_none())
}

/// The number behind a name, for somebody without one any four digits.
fn number_of(name: &str) -> u32 {
    let since = || std::time::UNIX_EPOCH.elapsed().map_or(0, |t| t.subsec_micros());
    static ANY: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    let digits = &name[name.trim_end_matches(|c: char| c.is_ascii_digit()).len()..];
    digits.parse().unwrap_or_else(|_| *ANY.get_or_init(since) % 9000)
}

/// Another name that is most likely free, and still fits.
fn with_number(name: &str, number: u32) -> String {
    let plain: String = name.trim_end_matches(|c: char| c.is_ascii_digit()).chars().take(12).collect();
    format!("{}{}", if plain.is_empty() { "Settler" } else { &plain }, 1000 + number % 9000)
}

/// Claims the name on the server and writes down here that it is theirs. This asks the server: on a
/// thread of its own.
pub fn claim() -> anyhow::Result<String> {
    use warpzone_core::accounts::RegisterOutcome as R;
    match Accounts::open().register(&current(), &warpzone_core::server_url())? {
        R::Registered(a) | R::Existing(a) => Ok(a.username),
        R::Offline(why) => anyhow::bail!("{why}"),
        R::NameTaken | R::NameRejected(_) | R::NoName => anyhow::bail!("{}", asks_again()),
    }
}

/// The server has given the account in play a name: it is written down here, too. (The client does
/// so by itself only when it signs in the next time.)
pub fn is_called(theirs: &warpzone_protocol::api::Account) {
    let all = Accounts::open();
    let done = all.identity(&current()).and_then(|i| all.note_login(&i.public_hex(), &warpzone_core::server_url(), theirs));
    match done {
        // (without a name nothing could be kept in the account)
        Ok(true) => *GENERATION.lock().unwrap() += 1,
        Ok(false) => {}
        Err(e) => log::warn!("account: its name is not kept: {e}"),
    }
}

/// What somebody reads who has to choose another name.
pub fn asks_again() -> String {
    refused().map_or_else(|| tr!("online-about"), |name| tr!("online-name-taken", name = name.as_str()))
}

/// As names are there: 3 to 16 of `A-Za-z0-9_-`, the first one a letter or digit.
fn fit_name(name: &str) -> String {
    let plain = name.chars().flat_map(|c| match c {
        'ä' => vec!['a', 'e'],
        'ö' => vec!['o', 'e'],
        'ü' => vec!['u', 'e'],
        'Ä' => vec!['A', 'e'],
        'Ö' => vec!['O', 'e'],
        'Ü' => vec!['U', 'e'],
        'ß' => vec!['s', 's'],
        ' ' | '.' => vec!['_'],
        c => vec![c],
    });
    let fits: String = plain.filter(|c| c.is_ascii_alphanumeric() || "_-".contains(*c)).collect();
    let fits: String = fits.trim_matches(['_', '-']).chars().take(16).collect();
    if warpzone_protocol::names::valid_username(&fits) { fits } else { with_number("", number_of("")) }
}

/// Somebody plays over Warpzone from now on. Their name is claimed there with the first contact.
pub fn begin(name: &str) -> anyhow::Result<()> {
    let name = name.trim();
    if !has_name() {
        // (before there is a key)
        anyhow::ensure!(warpzone_protocol::names::valid_username(name) && !warpzone_protocol::names::reserved_username(name), "{}", tr!("online-name-wrong"));
        let id = current();
        Accounts::open().rename(&id, name).map_err(|e| {
            log::info!("account: {name}: {e}");
            anyhow::anyhow!("{}", tr!("online-name-wrong"))
        })?;
    }
    save_dir_of(&current()).context("no folder for the account")?;
    *GENERATION.lock().unwrap() += 1;
    tell_others();
    Ok(())
}

/// The name to claim when this account has none on the server yet.
pub fn wanted_name() -> String {
    let account = Accounts::open().get(&current()).ok();
    let name = account.and_then(|a| a.username.or(a.pending_name));
    name.unwrap_or_else(|| std::env::var("WUSEL_NAME").unwrap_or_else(|_| "settler".into()))
}

/// The current account's save directory (created). Falls back to the old
/// shared user directory when the account's key cannot be read.
pub fn save_dir() -> PathBuf {
    let id = current();
    save_dir_of(&id).unwrap_or_else(|| {
        log::warn!("account {id}: no save directory, using the shared one");
        wusel_engine::paths::user_dir()
    })
}

/// With its time: the lists are sorted by it (Windows keeps it by itself, others do not).
fn copy(from: &Path, to: &Path) -> bool {
    let there = std::fs::copy(from, to).is_ok();
    if there && let Ok(when) = std::fs::metadata(from).and_then(|m| m.modified()) {
        _ = std::fs::File::options().write(true).open(to).and_then(|f| f.set_modified(when));
    }
    there
}

fn copy_tree(from: &Path, to: &Path) -> usize {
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
pub(crate) mod tests {
    use super::*;

    const HOMES: &str = "WUSEL_TEST_HOMES";

    /// Settings and homes belong to the whole process, and other tests read them, too: such a test
    /// runs in a process of its own. There it gets its folder, here nothing (it is through then).
    fn alone(name: &str, env: &[(&str, &str)]) -> Option<PathBuf> {
        alone_in("accounts", name, env)
    }

    pub(crate) fn alone_in(module: &str, name: &str, env: &[(&str, &str)]) -> Option<PathBuf> {
        if let Some(tmp) = std::env::var_os(HOMES) {
            return Some(tmp.into());
        }
        let tmp = std::env::temp_dir().join(format!("wusel-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        let run = std::process::Command::new(std::env::current_exe().unwrap())
            .args([&format!("{module}::tests::{name}"), "--exact", "--nocapture"])
            .env(HOMES, &tmp)
            .env("WARPZONE_HOME", tmp.join("wz"))
            .env("WUSEL_HOME", tmp.join("s4"))
            .env_remove("WARPZONE_LAUNCHED")
            .envs(env.iter().copied())
            .output()
            .unwrap();
        let _ = std::fs::remove_dir_all(&tmp);
        let text = String::from_utf8_lossy(&run.stdout) + String::from_utf8_lossy(&run.stderr);
        assert!(run.status.success() && text.contains("1 passed"), "{text}");
        None
    }

    fn write(file: PathBuf, text: &str) {
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, text).unwrap();
    }

    struct Tmp(PathBuf);

    impl Drop for Tmp {
        fn drop(&mut self) {
            _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn homes(name: &str) -> (Tmp, Homes) {
        let tmp = std::env::temp_dir().join(format!("wusel-homes-{name}-{}", std::process::id()));
        _ = std::fs::remove_dir_all(&tmp);
        let h = Homes { home: tmp.join("wz"), shared: tmp.join("own") };
        write(h.shared.join("settings.cfg"), "language = 1\n");
        (Tmp(tmp), h)
    }

    const ANNA: &str = "00000000000000aa";
    const BEN: &str = "00000000000000bb";

    #[test]
    fn who_plays_first_keeps_the_folder() {
        let (_tmp, h) = homes("first");
        write(h.shared.join("saves/a.s4save"), "x");
        let both = [ANNA.to_string(), BEN.to_string()];
        assert_eq!(h.of(ANNA, &both), h.shared);
        assert_eq!(h.of(BEN, &both), h.apart(BEN), "never into somebody else's");
        assert!(!h.apart(BEN).join("saves").exists() && !h.apart(ANNA).exists());
        assert_eq!(h.of(ANNA, &both), h.shared);
        // the same people with a new key: they go on; whoever has something of their own does, too
        write(h.apart(BEN).join("progress.cfg"), "won = co_r01\n");
        assert_eq!(h.of(BEN, &both[1..]), h.apart(BEN));
        let new = "00000000000000cc".to_string();
        assert_eq!(h.of(&new, &[new.clone()]), h.shared);
        assert_eq!(Note::read(&h.shared).owner, Some(new));
    }

    /// Only the build of Warpzone before version 4, or both builds.
    /// The same account with another key goes on in the same folder, but never over somebody's own things.
    #[test]
    fn another_key_keeps_the_folder() {
        let (_tmp, h) = homes("handed-on");
        assert_eq!(h.of("anna", &[]), h.shared);
        h.hand_on("berta", "clara");
        assert_eq!(Note::read(&h.shared).owner.as_deref(), Some("anna"));
        h.hand_on("anna", "anna2");
        assert_eq!((h.of("anna2", &[]), h.of("anna", &["anna2".into()])), (h.shared.clone(), h.apart("anna")));
        write(h.apart("dora").join("options.cfg"), "a = 1\n");
        h.hand_on("anna2", "dora");
        assert_eq!(h.of("dora", &["anna2".into()]), h.apart("dora"));
    }

    #[test]
    fn what_an_earlier_build_had_goes_on() {
        let (_tmp, h) = homes("earlier");
        let (own, all) = (h.apart(ANNA), [ANNA.to_string(), BEN.to_string()]);
        write(marker(&h.home), ANNA);
        write(own.join("saves/a.s4save"), "x");
        write(own.join("progress.cfg"), "won = co_r01\nwon = co_r02\n");
        write(own.join("options.cfg"), "scroll_speed = 7\n");
        // (long ago: a newer file in the other folder may be no more than a look at it)
        std::fs::File::options().write(true).open(own.join("options.cfg")).unwrap().set_modified(std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_000_000_000)).unwrap();
        // what they did with the other one meanwhile
        write(h.shared.join("saves/b.s4save"), "y");
        write(h.shared.join("progress.cfg"), "won = co_r02\nwon = co_r03\n");
        let mut won = Progress::default();
        won.won("s2:roman", "1", Default::default());
        won.save(&h.shared).unwrap();
        write(h.shared.join("widelands-scenarios.json"), r#"{"a": "1"}"#);
        write(h.shared.join("options.cfg"), "scroll_speed = 20\n");
        write(h.shared.join("library/s4/x/map.map"), "a map");

        assert_eq!(h.of(BEN, &all), h.apart(BEN), "the others begin anew, as they did");
        assert!(!h.apart(BEN).join("progress.cfg").exists());
        assert_eq!(h.of(ANNA, &all), own);
        let read = |f: &str| std::fs::read_to_string(own.join(f)).unwrap();
        assert_eq!(read("progress.cfg"), "won = co_r01\nwon = co_r02\nwon = co_r03\n");
        assert!(Progress::open(&own).0.win("s2:roman", "1").is_some());
        assert!(read("widelands-scenarios.json").contains("\"a\""));
        assert_eq!(read("options.cfg"), "scroll_speed = 7\n", "their own ones stay");
        assert_eq!(read("library/s4/x/map.map"), "a map");
        assert!(!own.join("saves/b.s4save").exists() && h.shared.join("saves/b.s4save").exists(), "the lists have both folders");
        // once: from now on nobody plays there any more
        write(own.join("options.cfg"), "scroll_speed = 5\n");
        write(h.shared.join("progress.cfg"), "won = co_r09\n");
        assert_eq!(h.of(ANNA, &all), own);
        assert!(!read("progress.cfg").contains("co_r09") && read("options.cfg").contains("5"));
    }

    #[test]
    fn an_account_without_options_gets_those_of_the_folder() {
        let (_tmp, h) = homes("options");
        write(marker(&h.home), ANNA);
        write(h.apart(ANNA).join("saves/a.s4save"), "x");
        write(h.shared.join("options.cfg"), "scroll_speed = 20\n");
        assert_eq!(h.of(ANNA, &[ANNA.to_string()]), h.apart(ANNA));
        assert_eq!(std::fs::read_to_string(h.apart(ANNA).join("options.cfg")).unwrap(), "scroll_speed = 20\n");
        assert!(h.shared.join("options.cfg").is_file());
    }

    #[test]
    fn names_that_fit() {
        for (name, fits) in [("Anna", "Anna"), ("Jörg Müller", "Joerg_Mueller"), ("a-very-long-name-of-somebody", "a-very-long-name"), ("_kim_", "kim")] {
            assert_eq!(fit_name(name), fits, "{name}");
        }
        // nobody's name, or none that is possible there: one that is most likely free
        for name in ["", "  x ", "Анна"] {
            let n = fit_name(name);
            assert!(n.starts_with("Settler") && n.len() == 11 && warpzone_protocol::names::valid_username(&n), "{n}");
        }
        assert_eq!([with_number("Anna", 41), with_number("Anna1041", 1042), with_number("a-very-long-name", 0)], ["Anna1041", "Anna2042", "a-very-long-1000"]);
    }

    /// Before anybody has said that they want to play there: no key, no account, no request, and
    /// everything is where it is without Warpzone. Afterwards it still is.
    #[test]
    fn nothing_before_somebody_wants_to() {
        // (whoever connects is counted)
        let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", server.local_addr().unwrap());
        let Some(tmp) = alone("nothing_before_somebody_wants_to", &[("WARPZONE_SERVER", &url), ("WUSEL_NAME", "Anna")]) else {
            server.set_nonblocking(true).unwrap();
            assert!(server.accept().is_err(), "somebody has asked the server");
            return;
        };
        crate::test_platform();
        let (wz, own) = (tmp.join("wz"), tmp.join("s4"));
        write(own.join("saves/old.s4save"), "x");
        write(own.join("progress.cfg"), "won = co_r01\n");
        let p = wusel_engine::platform::get();
        p.init();
        assert_eq!((p.save_dir(), p.player_name(), p.main_button()), (own.clone(), "Anna".into(), None));
        assert!(p.accounts().is_none() && p.replays().is_none() && p.neighbours().is_empty() && !p.manages_updates());
        assert!(!p.report_crash(&wusel_engine::platform::CrashReport::default()), "the public way");
        let online = p.online().unwrap();
        assert!(!online.opened() && !online.about().is_empty());
        assert_eq!(online.asks_name().as_deref(), Some("Anna"));
        assert!(wusel_engine::online::provider().browser().trouble().is_none());
        assert_eq!(crate::achievements::unlock(&["campaign-mission"]), Vec::<String>::new());
        assert!(!wz.exists(), "Warpzone's folder is not even made");
        // a name that cannot be: still nothing
        assert!(online.open("?").is_err() && !online.opened() && !wz.exists());

        // (switched off: that nobody asks the server is still true, and all else can be looked at)
        wusel_engine::settings::update(|s| s.online_service = false);
        online.open("Anna").unwrap();
        assert!(online.opened() && !crate::contact::allowed());
        assert_eq!((p.save_dir(), p.player_name()), (own.clone(), "Anna".into()), "nothing moves");
        assert!(p.accounts().is_none() && online.asks_name().is_none());
        assert!(wusel_engine::campaign::Progress::load().won.contains("co_r01"));
        assert!(has_played(), "also at the next start");
        assert!(wusel_engine::online::service().is_none());
        assert!(crate::net::transport().is_err());
        assert!(wusel_engine::paths::user_dir().join("earned.json").is_file(), "given with the first contact");

        // the name was somebody else's: they are asked again, and until then nobody is there
        let list = wz.join("accounts/index.json");
        let mut kept: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&list).unwrap()).unwrap();
        for a in kept.as_array_mut().unwrap() {
            a["name_conflict"] = true.into();
        }
        write(list, &kept.to_string());
        assert!(!online.opened() && online.about().contains("Anna"));
        let other = online.asks_name().unwrap();
        assert!(other.starts_with("Anna") && other.len() == 8, "{other}");
        online.open(&other).unwrap();
        assert!(online.opened() && p.player_name() == other);
    }

    /// Whoever comes from the launcher without a name gets one from the server, and the page of the
    /// account knows it at once.
    #[test]
    fn a_name_of_the_server_is_kept() {
        let Some(_tmp) = alone("a_name_of_the_server_is_kept", &[("WARPZONE_LAUNCHED", "1"), ("WARPZONE_SERVER", "http://127.0.0.1:9")]) else { return };
        crate::test_platform();
        save_dir();
        assert!(!has_name() && on_this_machine().unwrap().nameless.is_some());
        is_called(&warpzone_protocol::api::Account { id: 3, username: "settler72".into(), created: 0 });
        assert!(has_name() && wanted_name() == "settler72");
        let all = on_this_machine().unwrap();
        assert!(all.nameless.is_none() && all.names == ["settler72"], "{:?}", all.names);
    }

    /// Two accounts on one machine: the first one has what was there before, each keeps its own
    /// options, progress and saves, and switching switches all of it; machine settings stay shared.
    #[test]
    fn save_data_per_account() {
        let Some(tmp) = alone("save_data_per_account", &[("WARPZONE_LAUNCHED", "1")]) else { return };
        crate::test_platform();
        let (wz, s4) = (tmp.join("wz"), tmp.join("s4"));
        write(s4.join("saves/old.s4save"), "x");
        write(s4.join("progress.cfg"), "won = co_r01\n");
        write(s4.join("settings.cfg"), "language = 1\nfx_volume = 33\n");
        write(s4.join("options.cfg"), "scroll_speed = 7\n");
        let robin = Accounts::at(&wz).create("Robin").unwrap().id;

        assert_eq!(current(), PRIMARY);
        let a = save_dir();
        assert_eq!(a, s4);
        assert!(wusel_engine::campaign::Progress::load().won.contains("co_r01"));
        wusel_engine::settings::reload();
        let s = wusel_engine::settings::get();
        assert_eq!((s.language, s.fx, s.scroll_speed), (1, Some(33), 7));
        wusel_engine::settings::update(|s| {
            s.scroll_speed = 20;
            s.fx = Some(50);
        });

        switch(&robin);
        assert_eq!(current(), robin);
        assert_eq!(std::fs::read_to_string(wz.join("accounts/active")).unwrap(), robin);
        let b = save_dir();
        let key = Accounts::at(&wz).identity(&robin).unwrap().public_hex();
        assert_eq!(b, wz.join("saves").join(&key[..16]).join("wusel-engine"));
        // older builds learn whose savegames they can show: only those of who plays now
        let told = || wusel_engine::neighbours::told().into_iter().map(|n| n.folder).collect::<Vec<_>>();
        assert_eq!(told(), [b.clone()]);
        assert!(earlier().is_empty(), "nor does this one show somebody else's");
        assert!(wusel_engine::campaign::Progress::load().won.is_empty());
        let s = wusel_engine::settings::get();
        assert_eq!((s.language, s.fx, s.scroll_speed), (1, Some(50), 50));
        wusel_engine::settings::update(|s| s.scroll_speed = 3);

        switch(PRIMARY);
        assert_eq!(told(), [a.clone()]);
        assert_eq!(wusel_engine::settings::get().scroll_speed, 20);
        assert!(wusel_engine::paths::saves_dir().join("old.s4save").is_file());
        switch(&robin);
        assert_eq!(wusel_engine::settings::get().scroll_speed, 3);
        assert_eq!(generation(), 3);
    }
}

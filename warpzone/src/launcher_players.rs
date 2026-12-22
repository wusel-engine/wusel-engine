//! The Warpzone launcher's players on Android (integration.md §4 "Android",
//! "Show the launcher's players"): launcher 0.3.26+ passes
//! `warpzone.players`, a JSON array `[{"seed", "name", "account_id",
//! "server"}, …]` of its named players, the current one first. The first
//! becomes the `primary` account (its key the identity file), the others
//! further accounts, all with the launcher's names, so the account row
//! lists exactly the launcher's players. Accounts that came from the
//! launcher and are no longer there go again; accounts the game created
//! itself stay. Older launchers pass only `warpzone.identity`
//! (`launch::adopt_identity`).
//!
//! This is what `launch::adopt_players` of warpzone-core 0.3.26 does; the
//! core vendored here (0.2.0) does not have it yet, so it is done with its
//! `Accounts` and the same files. Which keys came from the launcher is kept
//! in `<home>/accounts/launcher.json`.
#![cfg_attr(not(target_os = "android"), allow(dead_code))]

use serde::Deserialize;
use serde_json::Value;
use std::collections::BTreeSet;
use std::io::{Error, ErrorKind, Result};
use std::path::Path;
use warpzone_core::accounts::{Accounts, PRIMARY};
use warpzone_core::identity::Identity;

#[derive(Deserialize, Debug, Clone)]
pub struct LauncherPlayer {
    pub seed: String,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub account_id: Option<i64>,
    #[serde(default)]
    pub server: Option<String>,
}

fn invalid(m: impl Into<String>) -> Error {
    Error::new(ErrorKind::InvalidInput, m.into())
}

fn seed_of(hex_seed: &str) -> Option<[u8; 32]> {
    hex::decode(hex_seed.trim()).ok()?.try_into().ok()
}

/// The players of a `warpzone.players` extra with a usable key (duplicates
/// dropped, the first kept). An empty list is an error.
pub fn parse(json: &str) -> Result<Vec<LauncherPlayer>> {
    let all: Vec<LauncherPlayer> = serde_json::from_str(json).map_err(|e| invalid(format!("warpzone.players: {e}")))?;
    let mut seen = BTreeSet::new();
    let list: Vec<LauncherPlayer> = all
        .into_iter()
        .filter(|p| seed_of(&p.seed).is_some_and(|s| seen.insert(s)))
        .collect();
    if list.is_empty() {
        return Err(invalid("warpzone.players: no player with a key"));
    }
    Ok(list)
}

/// The launcher's current player's key (hex seed), to compare with ours.
pub fn primary_seed(json: &str) -> Option<String> {
    parse(json).ok()?.into_iter().next().map(|p| p.seed.trim().to_ascii_lowercase())
}

/// [`adopt_players_at`] in this game's Warpzone home (`WARPZONE_HOME`).
pub fn adopt_players(json: &str) -> Result<bool> {
    adopt_players_at(&warpzone_core::paths::home(), json)
}

fn other(e: impl std::fmt::Display) -> Error {
    Error::other(e.to_string())
}

/// Make the launcher's players this game's accounts (see the module
/// comment). Returns whether the primary key changed: then a client made
/// before has the old key, and the account list must be read again.
pub fn adopt_players_at(home: &Path, json: &str) -> Result<bool> {
    let players = parse(json)?;
    let keys: Vec<(String, [u8; 32])> = players
        .iter()
        .map(|p| {
            let s = seed_of(&p.seed).expect("parse keeps valid keys");
            (Identity::from_seed(s).public_hex(), s)
        })
        .collect();

    // 1. the current player is the primary account (as adopt_identity:
    //    a different key there is kept as identity.key.old)
    let id_file = home.join("identity.key");
    let first_hex = hex::encode(keys[0].1);
    let changed = match std::fs::read_to_string(&id_file) {
        Ok(old) if old.trim().eq_ignore_ascii_case(&first_hex) => false,
        Ok(_) => {
            let mut keep = id_file.as_os_str().to_owned();
            keep.push(".old");
            std::fs::rename(&id_file, keep)?;
            true
        }
        Err(e) if e.kind() == ErrorKind::NotFound => true,
        Err(e) => return Err(e),
    };
    if changed {
        std::fs::create_dir_all(home)?;
        Identity::from_seed(keys[0].1).save(&id_file)?;
    }

    let accounts = Accounts::at(home);
    let list = accounts.list().map_err(other)?;
    let wanted: BTreeSet<&str> = keys.iter().map(|(pk, _)| pk.as_str()).collect();

    // 2. accounts the launcher gave us before and no longer has, and a
    //    further account that holds the primary's key now: gone
    let launcher_file = home.join("accounts").join("launcher.json");
    let before: BTreeSet<String> = std::fs::read(&launcher_file)
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default();
    let mut have: BTreeSet<String> = BTreeSet::new();
    for a in list.iter().filter(|a| a.id != PRIMARY) {
        let stale = before.contains(&a.public_key) && !wanted.contains(a.public_key.as_str());
        if stale || a.public_key == keys[0].0 || have.contains(&a.public_key) {
            log::info!("accounts: {} ({}) is no longer the launcher's", a.id, a.display_name());
            accounts.remove(&a.id).map_err(other)?;
        } else {
            have.insert(a.public_key.clone());
        }
    }

    // 3. the launcher's other players: further accounts with their own keys
    //    (written as key files; the index takes them up as it does keys of
    //    an interrupted `create`)
    for (pk, seed) in keys.iter().skip(1) {
        if have.contains(pk) {
            continue;
        }
        let id = loop {
            let id = hex::encode(rand::random::<[u8; 4]>());
            if !accounts.dir(&id).exists() && !list.iter().any(|a| a.id == id) {
                break id;
            }
        };
        let dir = accounts.dir(&id);
        std::fs::create_dir_all(&dir)?;
        Identity::from_seed(*seed).save(&dir.join("identity.key"))?;
    }
    accounts.list().map_err(other)?;

    // 4. their names, account ids and servers as the launcher knows them
    let index = home.join("accounts").join("index.json");
    let mut doc: Value = serde_json::from_slice(&std::fs::read(&index)?).map_err(other)?;
    if let Some(entries) = doc.as_array_mut() {
        for e in entries.iter_mut() {
            let Some(pk) = e.get("public_key").and_then(Value::as_str).map(str::to_string) else { continue };
            let Some(i) = keys.iter().position(|(k, _)| *k == pk) else { continue };
            let p = &players[i];
            let Some(o) = e.as_object_mut() else { continue };
            let name = p.name.as_deref().map(str::trim).filter(|n| !n.is_empty());
            match (name, p.account_id) {
                (Some(n), Some(_)) => {
                    o.insert("username".into(), n.into());
                    o.insert("pending_name".into(), Value::Null);
                    o.insert("name_conflict".into(), false.into());
                }
                // named in the launcher, not registered yet: the launcher
                // claims it; same key, so the same account
                (Some(n), None) if o.get("username").is_none_or(Value::is_null) => {
                    o.insert("pending_name".into(), n.into());
                }
                _ => {}
            }
            if let Some(id) = p.account_id {
                o.insert("account_id".into(), id.into());
            }
            if let Some(s) = p.server.as_deref().filter(|s| !s.is_empty()) {
                o.insert("server".into(), s.trim_end_matches('/').into());
            }
        }
    }
    warpzone_core::paths::write_atomic(&index, &serde_json::to_vec_pretty(&doc).map_err(other)?)?;
    // read back: the core must still understand the index
    accounts.list().map_err(other)?;

    let now: BTreeSet<String> = keys.into_iter().map(|(pk, _)| pk).collect();
    warpzone_core::paths::write_atomic(&launcher_file, &serde_json::to_vec(&now).map_err(other)?)?;
    Ok(changed)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn home() -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("wusel-lp-{}", rand::random::<u64>()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn players(v: &[(&str, &str, Option<i64>)]) -> String {
        let a: Vec<Value> = v
            .iter()
            .map(|(seed, name, id)| serde_json::json!({"seed": seed, "name": name, "account_id": id, "server": "https://wz.example/"}))
            .collect();
        serde_json::to_string(&a).unwrap()
    }

    fn names(h: &Path) -> Vec<(String, String, bool)> {
        Accounts::at(h)
            .list()
            .unwrap()
            .into_iter()
            .map(|a| (a.id.clone(), a.display_name().to_string(), a.is_registered()))
            .collect()
    }

    #[test]
    fn launcher_players_become_the_accounts() {
        crate::test_platform();
        let h = home();
        let (k1, k2, k3) = ("11".repeat(32), "22".repeat(32), "33".repeat(32));
        // a key of the game's own and an account it created itself
        Identity::from_seed([9; 32]).save(&h.join("identity.key")).unwrap();
        let own = Accounts::at(&h).create("Local").unwrap();

        assert!(adopt_players_at(&h, &players(&[(&k1, "Alice", Some(7)), (&k2, "Bob", Some(8))])).unwrap());
        assert!(h.join("identity.key.old").is_file());
        let n = names(&h);
        assert_eq!(n[0], ("primary".into(), "Alice".into(), true));
        assert!(n.iter().any(|x| x.1 == "Bob" && x.2));
        assert!(n.iter().any(|x| x.0 == own.id));
        assert_eq!(n.len(), 3);
        let a = Accounts::at(&h).get(PRIMARY).unwrap();
        assert_eq!((a.account_id, a.server.as_deref()), (Some(7), Some("https://wz.example")));

        // same again: nothing changes
        assert!(!adopt_players_at(&h, &players(&[(&k1, "Alice", Some(7)), (&k2, "Bob", Some(8))])).unwrap());
        assert_eq!(names(&h).len(), 3);

        // switched to Bob in the launcher, Carol new, Alice still there
        assert!(adopt_players_at(&h, &players(&[(&k2, "Bob", Some(8)), (&k1, "Alice", Some(7)), (&k3, "Carol", None)])).unwrap());
        let n = names(&h);
        assert_eq!(n[0].1, "Bob");
        assert_eq!(n.iter().filter(|x| x.1 == "Bob").count(), 1);
        assert!(n.iter().any(|x| x.1 == "Alice" && x.2));
        assert!(n.iter().any(|x| x.1 == "Carol" && !x.2));
        assert_eq!(n.len(), 4);

        // Alice and Carol removed from the launcher: gone here too; ours stays
        assert!(!adopt_players_at(&h, &players(&[(&k2, "Bob", Some(8))])).unwrap());
        let n = names(&h);
        assert_eq!(n.len(), 2, "{n:?}");
        assert!(n.iter().any(|x| x.0 == own.id));
        let _ = std::fs::remove_dir_all(&h);
    }

    #[test]
    fn bad_input() {
        crate::test_platform();
        let h = home();
        assert!(adopt_players_at(&h, "[]").is_err());
        assert!(adopt_players_at(&h, "nope").is_err());
        assert!(adopt_players_at(&h, r#"[{"seed":"zz"}]"#).is_err());
        assert_eq!(primary_seed(&players(&[(&"AB".repeat(32), "X", None)])), Some("ab".repeat(32)));
        let _ = std::fs::remove_dir_all(&h);
    }
}

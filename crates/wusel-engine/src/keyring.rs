// SPDX-License-Identifier: GPL-3.0-or-later

//! The keys of secret matches ([`wusel_net::keys`]) that belong to this player: a small file for each match in `keys/`,
//! beside their savegames. Nobody has to see or to type one.
//!
//! In it are the share of the player's own team, from the beginning of the match on, and the key itself once the match is
//! over: so a copy of the savegame that was made earlier opens, too. Where the player has an account that keeps such things,
//! it gets them as well ([`crate::platform::Platform::keys_changed`]).

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use wusel_net::keys::{self, Key, Lock, Secret};
use wusel_net::secret::Ring;

/// What is known of one match. JSON: new fields need a default.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Known {
    /// The shares this player has.
    pub shares: Vec<Key>,
    /// The key itself.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub key: Option<Key>,
    /// By which the key is known if somebody sends it ([`Lock::check`]).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub check: String,
}

impl Known {
    /// Everything that somebody else may need of it to open the match.
    pub fn all(&self) -> Vec<Key> {
        self.shares.iter().chain(&self.key).cloned().collect()
    }

    /// What either of two machines knows.
    pub fn and(mut self, other: Known) -> Known {
        for share in other.shares {
            if !self.shares.contains(&share) {
                self.shares.push(share);
            }
        }
        self.key = self.key.or(other.key);
        if self.check.is_empty() {
            self.check = other.check;
        }
        self
    }
}

/// The keys in a folder.
#[derive(Clone, Debug)]
pub struct Keyring {
    folder: PathBuf,
}

/// This player's. (Somebody else with an account of their own at this machine has others.)
pub fn own() -> Keyring {
    Keyring::in_folder(&crate::paths::set_in(crate::platform::get().save_dir()).join(FOLDER))
}

/// In the folder with what is the player's.
pub const FOLDER: &str = "keys";

/// The same for a room.
pub fn ring() -> Arc<dyn Ring> {
    Arc::new(own())
}

/// (It becomes a file's name, and comes from files and machines of others.)
fn is_id(id: &str) -> bool {
    id.len() == 32 && id.bytes().all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
}

impl Keyring {
    pub fn in_folder(folder: &Path) -> Keyring {
        Keyring { folder: folder.into() }
    }

    fn file(&self, id: &str) -> Option<PathBuf> {
        is_id(id).then(|| self.folder.join(format!("{id}.json")))
    }

    /// Of the match whose lock has this number.
    pub fn of(&self, id: &str) -> Known {
        let text = self.file(id).and_then(|f| std::fs::read(f).ok());
        text.and_then(|t| serde_json::from_slice(&t).ok()).unwrap_or_default()
    }

    /// Something more is known of a match.
    pub fn add(&self, id: &str, more: Known) {
        let Some(file) = self.file(id) else { return };
        let before = self.of(id);
        let now = before.clone().and(more);
        if now == before {
            return;
        }
        let written = serde_json::to_vec(&now).map_err(anyhow::Error::from).and_then(|t| Ok(wusel_files::replace(&file, &t)?));
        match written {
            Ok(()) => crate::platform::get().keys_changed(id, &now),
            Err(e) => log::warn!("the key of a secret match is not kept: {e:#}"),
        }
    }

    /// The key of this match is for everybody.
    pub fn release(&self, lock: &Lock, key: &Key) {
        if lock.fits(key) {
            self.add(&lock.id, Known { key: Some(key.clone()), check: lock.check.clone(), ..Known::default() });
        }
    }

    /// The player takes part in this match, as one of these, or it has come to its end.
    pub fn follow(&self, secret: &Secret, players: &[u8]) {
        let mine = players.iter().filter_map(|p| secret.lock.team_of(*p)).filter_map(|t| secret.share(t).cloned());
        let (shares, key): (Vec<Key>, _) = (mine.collect(), secret.open.then(|| secret.key()));
        if !shares.is_empty() || key.is_some() {
            self.add(&secret.lock.id, Known { shares, key, check: secret.lock.check.clone() });
        }
    }

    /// The keys of those of these matches that are over, for somebody who has not seen that: see
    /// [`wusel_net::secret::Word::Ask`].
    pub fn released(&self, ids: &[String]) -> Vec<(String, Key)> {
        ids.iter().filter_map(|id| Some((id.clone(), self.of(id).key?))).collect()
    }

    /// Everything that is known, match by match.
    pub fn all(&self) -> BTreeMap<String, Known> {
        let files = std::fs::read_dir(&self.folder).into_iter().flatten().flatten().map(|f| f.path());
        let ids = files.filter(|p| p.extension().is_some_and(|e| e == "json")).filter_map(|p| Some(p.file_stem()?.to_str()?.to_owned()));
        ids.filter(|id| is_id(id)).map(|id| (id.clone(), self.of(&id))).collect()
    }

    /// What another folder of this player knows is known here, too.
    pub fn take(&self, other: &Keyring) {
        other.all().into_iter().for_each(|(id, known)| self.add(&id, known));
    }

    /// The matches whose end this player has not seen.
    pub fn waiting(&self) -> Vec<String> {
        self.all().into_iter().filter(|(_, known)| known.key.is_none()).map(|(id, _)| id).collect()
    }
}

impl Ring for Keyring {
    fn keys(&self, id: &str) -> Vec<Key> {
        self.of(id).all()
    }

    fn waiting(&self) -> Vec<String> {
        Keyring::waiting(self)
    }

    fn released(&self, ids: &[String]) -> Vec<(String, Key)> {
        Keyring::released(self, ids)
    }

    fn found(&self, id: &str, key: &Key) {
        let known = self.of(id);
        if known.key.is_none() && keys::is_key_of(id, &known.check, key) {
            log::info!("the key of a secret match that is over has come");
            self.add(id, Known { key: Some(key.clone()), ..Known::default() });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn secret() -> Secret {
        Secret::new(vec![(1, vec![(1, "Ann".into()), (2, "Bob".into())]), (2, vec![(3, "Cora".into())])]).unwrap()
    }

    /// A key of somebody else on the disk would open the file for whoever looks for it.
    #[test]
    fn only_ones_own_share_is_kept_until_the_end() {
        let folder = std::env::temp_dir().join(format!("wusel-keyring-{}", std::process::id()));
        _ = std::fs::remove_dir_all(&folder);
        let (ring, mut s) = (Keyring::in_folder(&folder), secret());
        let id = s.lock.id.clone();
        assert_eq!(ring.of(&id), Known::default());

        ring.follow(&s, &[2, 1]);
        ring.follow(&s, &[2]);
        assert_eq!(ring.of(&id).all(), [s.share(0).unwrap().clone()]);
        assert_eq!(ring.waiting(), [id.clone()]);
        assert!(ring.released(&[id.clone()]).is_empty());
        // whoever only watches has none
        let other = secret();
        ring.follow(&other, &[0]);
        assert_eq!(ring.of(&other.lock.id), Known::default());

        // a key of another match is not taken for that of this one
        ring.release(&s.lock, &other.key());
        Ring::found(&ring, &id, &other.key());
        Ring::found(&ring, &other.lock.id, &other.key());
        assert!(ring.of(&id).key.is_none() && ring.of(&other.lock.id) == Known::default());
        s.open = true;
        ring.follow(&s, &[2]);
        assert_eq!(ring.of(&id).key, Some(s.key()));
        assert!(ring.waiting().is_empty());
        assert_eq!(ring.released(&[id.clone(), other.lock.id]), [(id, s.key())]);
        std::fs::remove_dir_all(&folder).unwrap();
    }

    /// Whoever was not there at the end could never open the savegame if the key of somebody else did not help.
    #[test]
    fn a_key_that_somebody_sends_is_kept() {
        let folder = std::env::temp_dir().join(format!("wusel-keyring-sent-{}", std::process::id()));
        _ = std::fs::remove_dir_all(&folder);
        let (ring, s) = (Keyring::in_folder(&folder), secret());
        let id = s.lock.id.as_str();
        ring.follow(&s, &[3]);
        assert_eq!(Ring::waiting(&ring), [id]);
        Ring::found(&ring, id, s.share(0).unwrap());
        assert!(ring.of(id).key.is_none(), "a share is not the key");
        Ring::found(&ring, id, &s.key());
        assert_eq!((ring.of(id).key, Ring::waiting(&ring).len()), (Some(s.key()), 0));
        // another release that the player has tried has a folder of its own, and may know of another match
        let (theirs, other) = (Keyring::in_folder(&folder.join("other")), secret());
        theirs.follow(&other, &[1]);
        theirs.add(id, Known { shares: vec![s.share(0).unwrap().clone()], ..Known::default() });
        ring.take(&theirs);
        assert_eq!((ring.all().len(), ring.of(id).shares.len(), ring.of(id).key), (2, 2, Some(s.key())));
        assert_eq!(Ring::waiting(&ring), [other.lock.id]);
        std::fs::remove_dir_all(&folder).unwrap();
    }

    /// The number of a match comes from a file that somebody may have made.
    #[test]
    fn no_number_leads_out_of_the_folder() {
        let ring = Keyring::in_folder(Path::new("/nowhere"));
        for id in ["", "../../settings", "0123456789abcdef0123456789abcde/", "0123456789ABCDEF0123456789abcdef"] {
            assert!(ring.file(id).is_none(), "{id}");
        }
        assert!(ring.file("0123456789abcdef0123456789abcdef").is_some());
    }
}

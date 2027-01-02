// SPDX-License-Identifier: GPL-3.0-or-later

//! The keys of secret matches ([`wusel_net::keys`]) that belong to this player: a small file for each match in `keys/`,
//! in the folder with everything else of theirs. Nobody has to see or to type one.
//!
//! In it are the share of the player's own team, from the beginning of the match on, and the key itself once the match is
//! over: so a copy of the savegame that was made earlier opens, too. Where the player has an account that keeps such things,
//! it gets them as well ([`crate::platform::Platform::keys_changed`]).

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use wusel_net::keys::{Key, Lock, Secret};

/// What is known of one match. JSON: new fields need a default.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Known {
    /// The shares this player has.
    pub shares: Vec<Key>,
    /// The key itself.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub key: Option<Key>,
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
        self
    }
}

/// The keys in a folder.
#[derive(Clone, Debug)]
pub struct Keyring {
    folder: PathBuf,
}

/// This player's.
pub fn own() -> Keyring {
    Keyring::in_folder(&crate::paths::set_in(crate::paths::user_dir()).join("keys"))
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
            self.add(&lock.id, Known { key: Some(key.clone()), ..Known::default() });
        }
    }

    /// The player takes part in this match, as one of these, or it has come to its end.
    pub fn follow(&self, secret: &Secret, players: &[u8]) {
        let mine = players.iter().filter_map(|p| secret.lock.team_of(*p)).filter_map(|t| secret.share(t).cloned());
        let known = Known { shares: mine.collect(), key: secret.open.then(|| secret.key()) };
        self.add(&secret.lock.id, known);
    }

    /// The matches of which more is known than one share, for somebody who has only that: see
    /// [`wusel_net::keys::Word::Ask`].
    pub fn released(&self, ids: &[String]) -> Vec<(String, Key)> {
        ids.iter().filter_map(|id| Some((id.clone(), self.of(id).key?))).collect()
    }

    /// The matches whose end this player has not seen.
    pub fn waiting(&self) -> Vec<String> {
        let files = std::fs::read_dir(&self.folder).into_iter().flatten().flatten().map(|f| f.path());
        let ids = files.filter_map(|p| Some(p.file_stem()?.to_str()?.to_owned()));
        ids.filter(|id| is_id(id) && self.of(id).key.is_none()).collect()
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
        assert!(ring.of(&id).key.is_none());
        s.open = true;
        ring.follow(&s, &[2]);
        assert_eq!(ring.of(&id).key, Some(s.key()));
        assert!(ring.waiting().is_empty());
        assert_eq!(ring.released(&[id.clone(), other.lock.id]), [(id, s.key())]);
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

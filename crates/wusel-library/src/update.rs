// SPDX-License-Identifier: GPL-3.0-or-later

//! Getting the newest list: at most once a day, only what changed, and never
//! at the cost of the list we have.

use crate::entry::Index;
use crate::error::{Error, Result};
use crate::facts::hex;
use crate::http::{Client, Request};
use crate::index::{self, Trust};
use crate::sign::{self, Key};
use crate::sketch;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// The files at [`ListAddress::url`], and in our own folder.
pub const INDEX: &str = "index.json.gz";
pub const SIGNATURE: &str = "index.json.gz.sig";
pub const SKETCHES: &str = "sketches.json.gz";
const STATE: &str = "state.json";
const MAX_SKETCHES: u64 = 32 << 20;
/// Seconds between two questions to the server.
pub const PAUSE: u64 = 86_400;

/// Where the list is published.
#[derive(Debug, Clone)]
pub struct ListAddress {
    /// The folder with the files, with `/` at its end.
    pub url: String,
    /// Names it may come from, also after being sent on, as in
    /// [`crate::Source::hosts`].
    pub hosts: Vec<String>,
}

pub type Sketches = HashMap<String, String>;

/// A list ready for use.
#[derive(Default)]
pub struct List {
    pub index: Index,
    pub sketches: Sketches,
    /// When the server was asked last.
    pub checked: Option<u64>,
}

#[derive(Default, Serialize, Deserialize)]
struct State {
    /// The address the files belong to.
    url: String,
    tag: Option<String>,
    checked: u64,
}

pub struct Lists<'a> {
    pub folder: PathBuf,
    pub keys: &'a [Key],
    pub trust: Trust,
}

pub fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

impl Lists<'_> {
    fn state(&self) -> State {
        let text = std::fs::read(self.folder.join(STATE)).ok();
        text.and_then(|t| serde_json::from_slice(&t).ok()).unwrap_or_default()
    }

    /// The newer one of the list loaded last and the one that came with the
    /// game. Neither being readable leaves an empty list.
    pub fn open(&self, built_in_index: &[u8], built_in_sketches: &[u8]) -> List {
        let checked = Some(self.state().checked).filter(|c| *c > 0);
        let mut own = self.read_own();
        if own.is_none() && self.folder.join(INDEX).exists() {
            // damaged or signed with a key that is no longer good: load it anew
            _ = std::fs::remove_file(self.folder.join(STATE));
        }
        if !built_in_index.is_empty() {
            match index::read(built_in_index, self.trust) {
                Ok((index, left_out)) if own.as_ref().is_none_or(|o| o.index.serial < index.serial) => {
                    log_left_out(&left_out);
                    let sketches = sketch::read_all(built_in_sketches).unwrap_or_default();
                    own = Some(List { index, sketches, checked: None });
                }
                Ok(_) => {}
                Err(e) => log::error!("the list of the game itself: {e}"),
            }
        }
        List { checked, ..own.unwrap_or_default() }
    }

    fn read_own(&self) -> Option<List> {
        let read = |name: &str| std::fs::read(self.folder.join(name)).ok();
        let (data, signature) = (read(INDEX)?, read(SIGNATURE)?);
        if !sign::is_signed(&data, &signature, self.keys) {
            return None;
        }
        let index = index::read(&data, self.trust).ok()?.0;
        let sketches = read(SKETCHES).filter(|s| fits(&index, s)).and_then(|s| sketch::read_all(&s)).unwrap_or_default();
        Some(List { index, sketches, checked: None })
    }

    /// Asks the server if a day has passed, or `now`. `None`: nothing new.
    /// `have`: the list in use.
    pub fn refresh(&self, client: &Client, at: &ListAddress, have: &Index, at_once: bool) -> Result<Option<List>> {
        let state = self.state();
        let same_place = state.url == at.url && self.folder.join(INDEX).exists();
        let clock = now();
        // a date in the future is a clock that was wrong
        if same_place && !at_once && state.checked <= clock && clock - state.checked < PAUSE {
            return Ok(None);
        }
        let address = |name: &str| format!("{}{name}", at.url);
        let ask = |name: &str, unless: Option<&str>, most: u64| {
            client.small(Request { url: &address(name), hosts: &at.hosts, unless, from: None }, most)
        };
        let tag = state.tag.as_deref().filter(|_| same_place);
        let (mut found, mut forged) = (None, false);
        // The two files can come from two lists if a new one is published
        // right now. Then the second look finds both.
        for _ in 0..2 {
            let Some((data, tag)) = ask(INDEX, tag, index::MAX_PACKED)? else { break };
            let (signature, _) = ask(SIGNATURE, None, 1000)?.ok_or(Error::Signature)?;
            if sign::is_signed(&data, &signature, self.keys) {
                found = Some((data, signature, tag));
                break;
            }
            forged = true;
        }
        let same = |tag: Option<String>| State { url: at.url.clone(), tag, checked: clock };
        let Some((data, signature, new_tag)) = found else {
            if forged {
                return Err(Error::Signature);
            }
            return self.unchanged(client, at, have, same(state.tag.clone()));
        };
        let (index, left_out) = index::read(&data, self.trust)?;
        log_left_out(&left_out);
        if index.serial < have.serial {
            return Err(Error::OlderList);
        }
        std::fs::create_dir_all(&self.folder)?;
        // Without a good sketch there is no picture; the list is still good.
        let sketches = self.sketches(client, at, &index).unwrap_or_else(|e| {
            log::warn!("sketches: {e}");
            Sketches::new()
        });
        replace(&self.folder.join(INDEX), &data)?;
        replace(&self.folder.join(SIGNATURE), &signature)?;
        self.save(&same(new_tag))?;
        Ok(Some(List { index, sketches, checked: Some(clock) }))
    }

    fn unchanged(&self, client: &Client, at: &ListAddress, have: &Index, state: State) -> Result<Option<List>> {
        self.save(&state)?;
        // perhaps the sketches did not arrive the last time
        let there = std::fs::read(self.folder.join(SKETCHES)).is_ok_and(|s| fits(have, &s));
        if there || have.sketches.is_none() {
            return Ok(None);
        }
        let sketches = self.sketches(client, at, have)?;
        Ok(Some(List { index: have.clone(), sketches, checked: Some(state.checked) }))
    }

    fn sketches(&self, client: &Client, at: &ListAddress, index: &Index) -> Result<Sketches> {
        if index.sketches.is_none() {
            return Ok(Sketches::new());
        }
        let path = self.folder.join(SKETCHES);
        let mut data = std::fs::read(&path).unwrap_or_default();
        if !fits(index, &data) {
            let url = format!("{}{SKETCHES}", at.url);
            let request = Request { url: &url, hosts: &at.hosts, ..Request::default() };
            data = client.small(request, MAX_SKETCHES)?.ok_or(Error::Gone)?.0;
            if !fits(index, &data) {
                return Err(Error::Changed);
            }
            replace(&path, &data)?;
        }
        sketch::read_all(&data).ok_or(Error::BrokenList("sketches".into()))
    }

    fn save(&self, state: &State) -> Result<()> {
        replace(&self.folder.join(STATE), &serde_json::to_vec(state).unwrap_or_default())
    }
}

/// The signature covers the hash of the sketches in the list.
fn fits(index: &Index, sketches: &[u8]) -> bool {
    index.sketches.as_ref().is_some_and(|p| p.sha256.eq_ignore_ascii_case(&hex(&Sha256::digest(sketches))))
}

fn log_left_out(left_out: &[String]) {
    for line in left_out.iter().take(20) {
        log::warn!("left out of the list: {line}");
    }
}

/// The old file stays until the new one is complete.
pub(crate) fn replace(path: &Path, data: &[u8]) -> Result<()> {
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)?;
    }
    let new = path.with_extension("new");
    let mut file = std::fs::File::create(&new)?;
    file.write_all(data)?;
    file.sync_all()?;
    drop(file);
    std::fs::rename(&new, path)?;
    Ok(())
}

// SPDX-License-Identifier: GPL-3.0-or-later

//! The last maps that were made. A map is opened several times until a match
//! runs: for the list, for its picture, for the match.

use std::sync::{Arc, Mutex, PoisonError};

const KEPT: usize = 2;

type All<K> = Vec<(K, Arc<Vec<u8>>)>;

pub struct Kept<K>(Mutex<All<K>>);

impl<K: Clone + PartialEq> Kept<K> {
    pub const fn new() -> Kept<K> {
        Kept(Mutex::new(Vec::new()))
    }

    /// The file made of a key, by `make` if it is not here.
    pub fn get(&self, key: &K, make: impl FnOnce() -> Vec<u8>) -> Arc<Vec<u8>> {
        let all = || self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((_, file)) = all().iter().find(|m| m.0 == *key) {
            return file.clone();
        }
        // (nobody waits for others here)
        let new = Arc::new(make());
        let mut all = all();
        all.insert(0, (key.clone(), new.clone()));
        all.truncate(KEPT);
        new
    }
}

// SPDX-License-Identifier: GPL-3.0-or-later

//! Files of an installation by name, whatever their upper and lower case.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// Remembers the folders it has read: a campaign asks for a hundred names in
/// the same one.
pub struct Files {
    root: PathBuf,
    folders: HashMap<PathBuf, HashMap<String, PathBuf>>,
}

impl Files {
    pub fn new(root: &Path) -> Self {
        Files { root: root.to_path_buf(), folders: HashMap::new() }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// A file or folder; `name` with `/`.
    pub fn find(&mut self, name: &str) -> Option<PathBuf> {
        let mut at = self.root.clone();
        for part in name.split('/') {
            let entries = self.folders.entry(at.clone()).or_insert_with(|| list(&at));
            match entries.get(&part.to_lowercase()) {
                Some(p) => at = p.clone(),
                None => {
                    // The Gold Edition of Settlers IV keeps files in archives,
                    // which its reader unpacks elsewhere.
                    let whole = self.root.join(name);
                    let unpacked = wusel_formats::install::resolve(&whole);
                    return unpacked.exists().then_some(unpacked);
                }
            }
        }
        Some(at)
    }
}

fn list(folder: &Path) -> HashMap<String, PathBuf> {
    let Ok(entries) = std::fs::read_dir(folder) else { return HashMap::new() };
    let mut paths: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
    paths.sort();
    let name = |p: &PathBuf| p.file_name().map(|n| n.to_string_lossy().to_lowercase());
    paths.into_iter().rev().filter_map(|p| Some((name(&p)?, p))).collect()
}

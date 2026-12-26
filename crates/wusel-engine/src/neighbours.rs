// SPDX-License-Identifier: GPL-3.0-or-later

//! Other builds of the engine on this machine, for example that of a launcher, which keep the
//! savegames of whoever plays in a folder of their own. The lists show those, too
//! (`Platform::neighbours`). They are only read there: a match that goes on from one of them is
//! saved in our own folder. A build whose folder the others cannot know tells it ([`tell`]).

use crate::{options, paths};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use wusel_formats::home;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Neighbour {
    /// Like `Platform::save_dir`: the savegames are in `saves` in it.
    pub folder: PathBuf,
    pub build: Build,
}

/// Which one it is, by the name of a launcher.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Build {
    Of(String),
    Without(String),
}

impl Build {
    pub fn words(&self) -> String {
        match self {
            Build::Of(name) => tr!("build-of", name = name.as_str()),
            Build::Without(name) => tr!("build-without", name = name.as_str()),
        }
    }
}

/// The file in the folder that all builds share: launchers and folders.
const NOTE: &str = "neighbours.json";

#[derive(Default, Serialize, Deserialize)]
#[serde(transparent)]
struct Note(BTreeMap<String, PathBuf>);

fn note_in(shared: &Path) -> Note {
    std::fs::read(shared.join(NOTE)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

/// The build of a launcher tells the others where whoever plays now has their savegames: at its
/// start, and whenever somebody else signs in.
pub fn tell(launcher: &str, folder: &Path) {
    if let Err(e) = tell_in(&paths::user_dir(), launcher, folder) {
        log::warn!("{NOTE}: {e:#}");
    }
}

fn tell_in(shared: &Path, launcher: &str, folder: &Path) -> anyhow::Result<()> {
    let (mut note, folder) = (note_in(shared), home::written(folder));
    if note.0.get(launcher) != Some(&folder) {
        note.0.insert(launcher.into(), folder);
        wusel_files::replace(&shared.join(NOTE), &serde_json::to_vec_pretty(&note)?)?;
    }
    Ok(())
}

/// What others have told.
pub fn told() -> Vec<Neighbour> {
    told_in(&paths::user_dir())
}

fn told_in(shared: &Path) -> Vec<Neighbour> {
    note_in(shared).0.into_iter().map(|(name, folder)| Neighbour { folder: home::read(&folder), build: Build::Of(name) }).collect()
}

/// Those whose savegames the lists show.
pub fn shown() -> Vec<Neighbour> {
    if !options::on("save_builds") {
        return Vec::new();
    }
    let platform = crate::platform::get();
    others(platform.neighbours(), &platform.save_dir())
}

fn others(mut all: Vec<Neighbour>, own: &Path) -> Vec<Neighbour> {
    let real = |p: &Path| p.canonicalize().unwrap_or_else(|_| p.into());
    let own = real(own);
    all.retain(|n| n.folder.join("saves").is_dir() && real(&n.folder) != own);
    all
}

/// Our own savegames, to know copies of them: a launcher's build may have taken ours along at its
/// first start, and nobody wants to see those twice.
pub struct Known(Vec<(u64, PathBuf)>);

impl Known {
    pub fn new<'a>(own: impl Iterator<Item = &'a Path>) -> Known {
        Known(own.filter_map(|p| Some((std::fs::metadata(p).ok()?.len(), p.into()))).collect())
    }

    pub fn has(&self, file: &Path) -> bool {
        let Ok(long) = std::fs::metadata(file).map(|m| m.len()) else { return false };
        let end = |p: &Path| end_of(p, long);
        let mut alike = self.0.iter().filter(|(n, _)| *n == long).peekable();
        // (hardly ever is there one of the same length that is another)
        alike.peek().is_some() && end(file).is_some_and(|e| alike.any(|(_, p)| end(p).as_ref() == Some(&e)))
    }
}

/// The last bytes of a savegame: they depend on all of it.
fn end_of(path: &Path, long: u64) -> Option<Vec<u8>> {
    let mut f = File::open(path).ok()?;
    f.seek(SeekFrom::Start(long.saturating_sub(4 << 10))).ok()?;
    let mut end = Vec::new();
    f.read_to_end(&mut end).ok()?;
    Some(end)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str) -> Folder {
            let f = std::env::temp_dir().join(format!("wusel-neighbours-{name}-{}", std::process::id()));
            _ = std::fs::remove_dir_all(&f);
            std::fs::create_dir_all(&f).unwrap();
            Folder(f.canonicalize().unwrap())
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn a_launcher_tells_where_its_savegames_are() {
        let f = Folder::new("told");
        let (ann, ben) = (f.0.join("ann"), f.0.join("ben"));
        assert_eq!(told_in(&f.0), []);
        tell_in(&f.0, "Launcher", &ann).unwrap();
        // somebody else signs in: only they are shown from now on
        tell_in(&f.0, "Launcher", &ben).unwrap();
        assert_eq!(told_in(&f.0), [Neighbour { folder: ben.clone(), build: Build::Of("Launcher".into()) }]);
        // nothing is there yet, and nobody is their own neighbour
        assert_eq!(others(told_in(&f.0), &ann), []);
        std::fs::create_dir_all(ben.join("saves")).unwrap();
        assert_eq!(others(told_in(&f.0), &ann).len(), 1);
        assert_eq!(others(told_in(&f.0), &ben), []);
        std::fs::write(f.0.join(NOTE), "{ no").unwrap();
        assert_eq!(told_in(&f.0), []);
    }

    #[test]
    fn copies_are_known() {
        let f = Folder::new("copies");
        let write = |name: &str, what: &str| {
            let p = f.0.join(name);
            std::fs::write(&p, what).unwrap();
            p
        };
        let own = [write("a.wsave", "winter"), write("b.wsave", "spring")];
        let known = Known::new(own.iter().map(|p| p.as_path()));
        assert!(known.has(&write("copy.wsave", "winter")), "whatever its name is");
        assert!(!known.has(&write("other.wsave", "summer")) && !known.has(&write("longer.wsave", "winter 2")));
        assert!(!known.has(&f.0.join("none.wsave")));
    }
}

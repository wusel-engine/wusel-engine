// SPDX-License-Identifier: GPL-3.0-or-later

//! Savegames of Settlers IV that an older version has written. They load as they are; whoever wants to has them written
//! anew in today's format, or put away. In both cases the old files are kept, in a folder beside the others.

use super::{MAGIC, MAGIC_V1, is_named, load_s4, save_s4};
use anyhow::{Context, Result, ensure};
use std::fs;
use std::io::Read;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use wusel_game::rules::Rules;

/// The folder for the old files, beside the savegames. (No list shows what is in it.)
pub const ASIDE: &str = "older";

/// What can be done with them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wish {
    Renew,
    PutAside,
}

/// The older ones in this folder. Only the beginning of each file is read.
pub fn in_folder(folder: &Path) -> Vec<PathBuf> {
    let files = fs::read_dir(folder).into_iter().flatten().flatten().map(|e| e.path());
    let mut all: Vec<_> = files.filter(|p| is_named(p) && is_older(p)).collect();
    all.sort();
    all
}

fn is_older(path: &Path) -> bool {
    let mut first = [0; 24];
    if fs::File::open(path).and_then(|mut f| f.read_exact(&mut first)).is_err() {
        return false;
    }
    let format = u32::from_le_bytes([first[20], first[21], first[22], first[23]]);
    first[..8] == *MAGIC_V1 || first[..8] == *MAGIC && format < wusel_game::SAVE_FORMAT
}

/// So many of them it is done with. The others are as they were.
pub fn serve(files: &[PathBuf], wish: Wish, rules: Option<&Arc<Rules>>) -> usize {
    let one = |path: &PathBuf| match (wish, rules) {
        (Wish::Renew, Some(rules)) => renew(path, rules),
        (Wish::Renew, None) => Err(anyhow::anyhow!("the files of Settlers IV are missing")),
        (Wish::PutAside, _) => put_aside(path),
    };
    each(files, one)
}

/// A damaged file may make a mistake of ours out of what it says: that one stays as it is, and the others go on.
fn each(files: &[PathBuf], one: impl Fn(&PathBuf) -> Result<()>) -> usize {
    let try_one = |path: &PathBuf| catch_unwind(AssertUnwindSafe(|| one(path))).unwrap_or_else(|_| Err(anyhow::anyhow!("the file is damaged")));
    let done = |path: &&PathBuf| try_one(*path).inspect_err(|e| log::warn!("{} stays as it is: {e:#}", path.display())).is_ok();
    files.iter().filter(done).count()
}

/// Where the old file goes: nothing that is there already is replaced.
fn place_for(path: &Path) -> Result<PathBuf> {
    let folder = path.with_file_name(ASIDE);
    fs::create_dir_all(&folder).with_context(|| folder.display().to_string())?;
    let (stem, end) = (path.file_stem().unwrap_or_default().to_string_lossy(), path.extension().unwrap_or_default().to_string_lossy());
    let names = std::iter::once(format!("{stem}.{end}")).chain((2..1000).map(|n| format!("{stem} {n}.{end}")));
    names.map(|n| folder.join(n)).find(|p| !p.exists()).context("no name is free for it")
}

fn put_aside(path: &Path) -> Result<()> {
    wusel_files::rename(path, &place_for(path)?).with_context(|| path.display().to_string())
}

/// At every moment there is a whole file under its name, and the new one counts only if it is the same match.
fn renew(path: &Path, rules: &Arc<Rules>) -> Result<()> {
    let written = fs::metadata(path)?.modified()?;
    let data = fs::read(path)?;
    let old = load_s4(&data, path, rules.clone())?;
    let new = save_s4(&old.game, &old.crew.to_bytes(), old.texture_set, &old.desk)?;
    let again = load_s4(&new, path, rules.clone())?;
    ensure!(again.game.state_hash() == old.game.state_hash(), "written anew it is not the same match");
    let kept = place_for(path)?;
    let replaced = || -> Result<()> {
        // (whole and on the disk before the other one goes)
        wusel_files::replace(&kept, &data)?;
        dated(&kept, written);
        // (somebody may have begun to play in the meantime)
        ensure!(fs::metadata(path)?.modified()? == written, "there is a new one under this name");
        Ok(wusel_files::replace(path, &new)?)
    };
    replaced().inspect_err(|_| _ = fs::remove_file(&kept))?;
    dated(path, written);
    Ok(())
}

/// Lists are in the order in which matches were played.
fn dated(path: &Path, when: std::time::SystemTime) {
    _ = fs::File::options().write(true).open(path).and_then(|f| f.set_modified(when));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::savegame::{kind_of, load, seal};

    fn a_folder(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("wusel-older-{}-{name}", std::process::id()));
        _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        folder
    }

    /// As far as the beginning says it.
    fn begun(format: u32) -> Vec<u8> {
        [&MAGIC[..], &[0; 12], &format.to_le_bytes(), b"\x010", &[7; 40]].concat()
    }

    #[test]
    fn only_older_ones_are_found_and_nothing_is_lost() {
        let folder = a_folder("found");
        let put = |name: &str, what: &[u8]| fs::write(folder.join(name), what).unwrap();
        put("new.wuselsave", &begun(wusel_game::SAVE_FORMAT));
        put("newer.wuselsave", &begun(wusel_game::SAVE_FORMAT + 1));
        put("old.wuselsave", &begun(wusel_game::SAVE_FORMAT - 1));
        put("first.s4save", &[&MAGIC_V1[..], &[1; 60]].concat());
        put("letter.txt", &begun(1));
        put("empty.wuselsave", b"");
        let names = |all: &[PathBuf]| all.iter().map(|p| p.file_name().unwrap().to_string_lossy().into_owned()).collect::<Vec<_>>();
        let all = in_folder(&folder);
        assert_eq!(names(&all), ["first.s4save", "old.wuselsave"]);

        // (nothing can be done with these, so they stay)
        assert_eq!(serve(&all, Wish::Renew, None), 0);
        assert_eq!(in_folder(&folder), all);

        assert_eq!(serve(&all, Wish::PutAside, None), 2);
        assert_eq!(in_folder(&folder), Vec::<PathBuf>::new());
        assert_eq!(fs::read(folder.join("older/old.wuselsave")).unwrap(), begun(wusel_game::SAVE_FORMAT - 1));
        // another one of the same name does not take its place
        put("old.wuselsave", &begun(3));
        assert_eq!(serve(&in_folder(&folder), Wish::PutAside, None), 1);
        assert_eq!(fs::read(folder.join("older/old.wuselsave")).unwrap(), begun(wusel_game::SAVE_FORMAT - 1));
        assert_eq!(fs::read(folder.join("older/old 2.wuselsave")).unwrap(), begun(3));
        assert!(folder.join("new.wuselsave").is_file() && folder.join("newer.wuselsave").is_file());
        fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn one_that_breaks_us_does_not_stop_the_others() {
        let files = ["a", "damaged", "b"].map(PathBuf::from);
        let one = |path: &PathBuf| {
            assert!(!path.ends_with("damaged"), "this is what the test is for");
            Ok(())
        };
        assert_eq!(each(&files, one), 2);
    }

    /// States of older releases (see `old_releases_load`), written anew: the same match, the old file beside it, and the date
    /// of before. A damaged one stays where it is.
    #[test]
    fn written_anew_they_are_the_same_matches() {
        let Some((rules, files)) = crate::savegame::tests::states_of_releases() else { return };
        let folder = a_folder("anew");
        let path = folder.join("castle.wuselsave");
        let when = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_790_000_000);
        for f in files.iter().step_by(files.len().div_ceil(4).max(1)) {
            let mut file = MAGIC_V1.to_vec();
            file.extend_from_slice(&rules.hash.to_le_bytes());
            file.extend_from_slice(&2u32.to_le_bytes());
            file.extend_from_slice(&wusel_net::msg::compress(&fs::read(f).unwrap()));
            seal(&mut file);
            fs::write(&path, &file).unwrap();
            dated(&path, when);
            let before = load(&path, rules.clone()).unwrap();
            assert_eq!(serve(&in_folder(&folder), Wish::Renew, Some(&rules)), 1, "{}", f.display());
            assert_eq!(in_folder(&folder), Vec::<PathBuf>::new());
            let after = load(&path, rules.clone()).unwrap();
            assert_eq!((after.game.state_hash(), after.texture_set), (before.game.state_hash(), 2), "{}", f.display());
            assert_eq!(fs::read(folder.join("older/castle.wuselsave")).unwrap(), file);
            assert_eq!(fs::metadata(&path).unwrap().modified().unwrap(), when);
            fs::remove_dir_all(folder.join(ASIDE)).unwrap();
        }
        fs::write(&path, [&MAGIC_V1[..], &[9; 90]].concat()).unwrap();
        assert_eq!(serve(&in_folder(&folder), Wish::Renew, Some(&rules)), 0);
        assert!(kind_of(&path).is_some() && !folder.join("older/castle.wuselsave").exists());
        fs::remove_dir_all(&folder).unwrap();
    }
}

// SPDX-License-Identifier: GPL-3.0-or-later

//! At a start: what earlier versions kept elsewhere comes to where it lies now, and what was left half done is ended or goes.
//!
//! ```text
//! <program>/games/The Settlers II/Add-ons/10th Anniversary, Widelands
//! <program>/games/The Settlers IV/Plugins/HDPatch
//! <program>/games/unfinished/               only while something is being made
//! the cache (`wusel_formats::home::cache`)  one for everything, was: cache, lib-cache
//! ```
//!
//! Only what is one step on the disk is done here, so that nobody waits; what has to be copied from one disk to another comes
//! later, beside the pages ([`super::own`]). Nothing goes before the new place has all of it. Each step can be done again:
//! whatever ends the program in the middle, the next start goes on.

use super::{gather, own, settling};
use crate::{paths, remembered, settings};
use std::io::Result;
use std::path::{Path, PathBuf};
use wusel_files::carry;
use wusel_formats::home;
use wusel_library::store;
use wusel_match::files;

/// Once, before anything reads what it moves. Nothing happens while another program of ours runs with the same folders.
pub(crate) fn begin() {
    if home::instance() != 1 {
        return;
    }
    let Some(_only) = own::only_one() else { return };
    caches(&paths::user_dir(), &home::cache());
    if cfg!(target_os = "android") {
        return;
    }
    let (folders, games) = (gather::library_folders(), home::copies());
    // (a program that keeps its things in the usual place reads the copies there: they are tidied another time)
    let read = paths::user_dir() != home::usual() && crate::edition::free_to_change(&home::usual()).is_err();
    for copies in own::places().into_iter().filter(|c| !read || *c == games) {
        carry::tidy(&copies, &|name| in_use(&copies, name) || settling::wants(name) || folders.goes_on(name));
    }
    settling::tidy(&folders.data);
    let mut moved = folders.move_over();
    moved.extend(tenth(&games));
    follow(&moved);
}

/// Something in the folder for what is not complete yet that somebody works on right now.
pub(crate) fn in_use(copies: &Path, name: &str) -> bool {
    store::is_at_work(&copies.join(carry::UNFINISHED).join(name)) || settling::is_loading(name)
}

// ---- the caches ----

/// The two from before, in our data. (Not through links, should somebody have put one there.)
fn caches(data: &Path, cache: &Path) {
    // (maps that nobody has saved yet lay in it for a while)
    let without_maps = |cache: &Path| match wusel_setup::maps_out(cache, data) {
        Ok(()) => true,
        Err(e) => {
            log::warn!("maps that nobody has saved yet stay in {} for now: {e}", cache.display());
            false
        }
    };
    without_maps(cache);
    for (name, to) in [("cache", cache.to_path_buf()), ("lib-cache", cache.join("archives"))] {
        let old = data.join(name);
        let same = || old == to || old.canonicalize().ok().zip(to.canonicalize().ok()).is_some_and(|(a, b)| a == b);
        if !is_folder(&old) || same() || !without_maps(&old) {
            continue;
        }
        match move_or_drop(&old, &to) {
            Ok(()) => log::info!("{} is in {} now", old.display(), to.display()),
            Err(e) => log::warn!("{} stays for now: {e}", old.display()),
        }
    }
}

fn is_folder(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_ok_and(|m| m.is_dir())
}

/// What is made again by itself: what cannot be moved, or is there already, goes.
fn move_or_drop(old: &Path, to: &Path) -> Result<()> {
    std::fs::create_dir_all(to)?;
    for e in std::fs::read_dir(old)? {
        let (path, place) = { let e = e?; (e.path(), to.join(e.file_name())) };
        if std::fs::symlink_metadata(&place).is_err() && wusel_files::rename(&path, &place).is_ok() {
            continue;
        }
        if is_folder(&path) { std::fs::remove_dir_all(&path)? } else { std::fs::remove_file(&path)? }
    }
    std::fs::remove_dir(old)
}

// ---- the games ----

/// The 10th Anniversary in a folder of its own beside the games, as some have it. An empty one goes, and one that somebody has
/// installed there stays.
fn tenth(games: &Path) -> Option<(PathBuf, PathBuf)> {
    let old = games.join("The Settlers II 10th Anniversary");
    let place = store::ADD_ONS.iter().fold(games.to_path_buf(), |p, n| p.join(n)).join(store::TENTH);
    if !is_folder(games) || !is_folder(&old) || wusel_formats::install::is_installed(&old) {
        return None;
    }
    if !files::is_tenth(&old) || !carry::is_free(&place, false) {
        _ = std::fs::remove_dir(&old);
        return None;
    }
    let moved = if carry::origin(&old).is_some() {
        carry::bring_in(games, &old, &place)
    } else {
        place.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|()| wusel_files::rename(&old, &place))
    };
    match moved {
        Ok(()) => Some((old, place)),
        Err(e) => {
            log::warn!("{} stays where it is: {e}", old.display());
            None
        }
    }
}

/// The settings and the matches that somebody has prepared name files in what has moved.
fn follow(moved: &[(PathBuf, PathBuf)]) {
    if moved.is_empty() {
        return;
    }
    settings::update(|s| {
        for f in s.folders.values_mut().chain(&mut s.last_map) {
            if let Some(new) = now(moved, f) {
                *f = new;
            }
        }
    });
    for mut plan in remembered::plans() {
        let Some(map) = plan.path.as_deref().and_then(|p| now(moved, p)) else { continue };
        plan.path = Some(map);
        if let Err(e) = remembered::save_plan(&plan) {
            log::warn!("the match {}: {e}", plan.name);
        }
    }
}

/// Where this is now, if it lay in one of these.
fn now(moved: &[(PathBuf, PathBuf)], path: &Path) -> Option<PathBuf> {
    moved.iter().find_map(|(old, new)| {
        let rest = path.strip_prefix(old).ok()?;
        Some(if rest.as_os_str().is_empty() { new.clone() } else { new.join(rest) })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Top(PathBuf);

    impl Top {
        fn new(name: &str) -> Top {
            let top = std::env::temp_dir().join(format!("wusel-tree-{name}-{}", std::process::id()));
            _ = std::fs::remove_dir_all(&top);
            Top(top)
        }

        fn write(&self, files: &[&str]) {
            for f in files {
                let p = self.0.join(f);
                std::fs::create_dir_all(p.parent().unwrap()).unwrap();
                std::fs::write(p, f).unwrap();
            }
        }

        /// What was in them says where they were.
        fn all(&self) -> Vec<(String, String)> {
            let seen = |f: &PathBuf| f.strip_prefix(&self.0).unwrap().display().to_string().replace('\\', "/");
            let mut all: Vec<_> = crate::updater::walk(&self.0).iter().map(|f| (seen(f), std::fs::read_to_string(f).unwrap())).collect();
            all.sort();
            all
        }
    }

    impl Drop for Top {
        fn drop(&mut self) {
            carry::unlock_all(&self.0);
            _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn named(all: &[(&str, &str)]) -> Vec<(String, String)> {
        all.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect()
    }

    /// As 0.5 had it: two folders among the settings, and (on Windows) one elsewhere that is in use already. The maps of the
    /// editor are no cache: they stay, and come out of it.
    #[test]
    fn two_caches_become_one() {
        let top = Top::new("caches");
        top.write(&["data/settings.cfg", "data/cache/seen/1", "data/cache/models", "data/lib-cache/a.zip", "data/map-copies/x.map", "data/map-copies/y.map"]);
        top.write(&["local/cache/models", "local/cache/map-copies/z.map"]);
        let (data, cache) = (top.0.join("data"), top.0.join("local/cache"));
        caches(&data, &cache);
        let after = named(&[
            ("data/map-copies/x.map", "data/map-copies/x.map"),
            ("data/map-copies/y.map", "data/map-copies/y.map"),
            ("data/map-copies/z.map", "local/cache/map-copies/z.map"),
            ("data/settings.cfg", "data/settings.cfg"),
            ("local/cache/archives/a.zip", "data/lib-cache/a.zip"),
            ("local/cache/models", "local/cache/models"),
            ("local/cache/seen/1", "data/cache/seen/1"),
        ]);
        assert_eq!(top.all(), after);
        assert!(!data.join("cache").exists() && !data.join("lib-cache").exists() && !cache.join("map-copies").exists());
        // once more: a map with the same name is not lost
        top.write(&["local/cache/map-copies/x.map", "data/cache/seen/1"]);
        std::fs::write(cache.join("map-copies/x.map"), "another").unwrap();
        caches(&data, &cache);
        let maps: Vec<String> = top.all().into_iter().filter(|f| f.0.contains("map-copies")).map(|f| f.1).collect();
        assert!(maps.len() == 4 && maps.contains(&"another".to_string()) && maps.contains(&"data/map-copies/x.map".to_string()), "{maps:?}");
    }

    /// Beside the program, or on Linux: the cache is where one of them was.
    #[test]
    fn the_cache_stays_where_it_is() {
        let top = Top::new("stays");
        top.write(&["cache/models", "lib-cache/a.zip"]);
        caches(&top.0, &top.0.join("cache"));
        assert_eq!(top.all(), named(&[("cache/archives/a.zip", "lib-cache/a.zip"), ("cache/models", "cache/models")]));
    }

    #[cfg(unix)]
    #[test]
    fn nothing_behind_a_link_goes() {
        let top = Top::new("links");
        top.write(&["elsewhere/mine", "elsewhere/too/mine", "data/cache/a"]);
        std::os::unix::fs::symlink(top.0.join("elsewhere"), top.0.join("data/lib-cache")).unwrap();
        std::os::unix::fs::symlink(top.0.join("elsewhere"), top.0.join("data/cache/link")).unwrap();
        std::fs::create_dir_all(top.0.join("new/link")).unwrap();
        caches(&top.0.join("data"), &top.0.join("new"));
        assert!(top.0.join("elsewhere/mine").is_file() && top.0.join("elsewhere/too/mine").is_file() && top.0.join("data/lib-cache/mine").is_file());
    }

    #[test]
    fn the_tenth_anniversary_comes_to_two() {
        let top = Top::new("tenth");
        let old = "games/The Settlers II 10th Anniversary";
        let inside = ["data/settings/buildings.xml", "data/character/a", "data/buildings/b"];
        let games = top.0.join("games");
        std::fs::create_dir_all(top.0.join(old)).unwrap();
        assert!(tenth(&games).is_none() && !top.0.join(old).exists(), "an empty one goes");
        top.write(&inside.map(|f| format!("{old}/{f}")).each_ref().map(String::as_str));
        top.write(&["games/The Settlers II/DATA/x"]);
        let (from, to) = tenth(&games).unwrap();
        assert!(to == games.join("The Settlers II/Add-ons/10th Anniversary") && files::is_tenth(&to) && !from.exists());
        assert!(games.join("The Settlers II/DATA/x").is_file());
        assert_eq!(now(&[(from.clone(), to.clone())], &from.join("data/a")), Some(to.join("data/a")));
        assert_eq!((now(&[(from.clone(), to.clone())], &from), now(&[(from, to.clone())], &top.0)), (Some(to), None));
        // one that has its place already: both stay
        top.write(&inside.map(|f| format!("{old}/{f}")).each_ref().map(String::as_str));
        assert!(tenth(&games).is_none() && files::is_tenth(&top.0.join(old)));
        // nothing moves behind a link
        #[cfg(unix)]
        {
            std::fs::remove_dir_all(games.join("The Settlers II/Add-ons")).unwrap();
            std::os::unix::fs::symlink(&games, top.0.join("link")).unwrap();
            assert!(tenth(&top.0.join("link")).is_none() && files::is_tenth(&top.0.join(old)));
            assert!(tenth(&games).is_some());
        }
    }
}

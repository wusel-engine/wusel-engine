// SPDX-License-Identifier: GPL-3.0-or-later

//! A folder somebody has chosen for a game: which games are in it, what is
//! missing if it is not the one, and what the address means that Android's
//! window for folders gives back.

use crate::{GameId, files::entry};
use std::path::{Component, Path, PathBuf};

/// The games in a folder: in itself, in the folders directly in it, or, if it
/// is one of the folders of a game (`Map`, `DATA`), around it.
pub fn games_in(folder: &Path) -> Vec<(GameId, PathBuf)> {
    let mut below: Vec<PathBuf> =
        std::fs::read_dir(folder).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
    below.sort();
    let mut found: Vec<(GameId, PathBuf)> = Vec::new();
    for place in std::iter::once(folder.to_path_buf()).chain(below) {
        for game in GameId::ALL {
            if game.is_in(&place) && !found.iter().any(|f| f.0 == game) {
                found.push((game, place.clone()));
            }
        }
    }
    if let (true, Some(around)) = (found.is_empty(), folder.parent()) {
        found.extend(GameId::ALL.into_iter().filter(|g| g.is_in(around)).map(|g| (g, around.to_path_buf())));
    }
    found
}

/// What has to be in the folder of a game, as people see it in a file manager: name, and a file or
/// folder that tells it from others of this name.
fn parts(game: GameId) -> &'static [(&'static str, &'static [&'static str])] {
    match game {
        // (its files lie there in the History Edition)
        GameId::S1 => &[("loca", &["loca", "SPAE.PA"])],
        GameId::S2 => &[("DATA", &["DATA", "MAP_0_Z.LST"]), ("GFX", &["GFX", "PALETTE"])],
        GameId::S3 => &[("GFX", &["GFX"]), ("MAP", &["MAP"])],
        GameId::S4 => &[("Gfx", &["Gfx"]), ("Map", &["Map"])],
        GameId::Wl => &[("tribes", &["tribes", "initialization"]), ("world", &["world"]), ("scripting", &["scripting"])],
    }
}

/// What makes a folder that of a game but is not in this one. As many names as [`all_parts`]
/// means: it is another folder altogether.
pub fn lacks(game: GameId, folder: &Path) -> Vec<&'static str> {
    let there = |path: &[&str]| {
        let mut at = Some(folder.to_path_buf());
        for name in path {
            at = at.and_then(|p| entry(&p, |n| n.eq_ignore_ascii_case(name)));
        }
        at.is_some()
    };
    parts(game).iter().filter(|p| !there(p.1)).map(|p| p.0).collect()
}

/// What to look for in the folder of a game.
pub fn all_parts(game: GameId) -> Vec<&'static str> {
    parts(game).iter().map(|p| p.0).collect()
}

/// The folder that an address of Android's window for folders means, such as
/// `content://com.android.externalstorage.documents/tree/primary%3AGames`.
/// `storage`: the player's own part of the shared storage, usually
/// `/storage/emulated/0`. `None`: it is no folder of the device (a cloud, say).
pub fn of_tree(address: &str, storage: &Path) -> Option<PathBuf> {
    let rest = address.strip_prefix("content://")?;
    let (provider, path) = rest.split_once('/')?;
    // (what follows `document/` is the same folder once more)
    let id = decoded(path.strip_prefix("tree/")?.split(['/', '?', '#']).next()?)?;
    let (volume, inside) = id.split_once(':').unwrap_or((&id, ""));
    let folder = match (provider, volume) {
        // its own words for a place that is no disk
        ("com.android.providers.downloads.documents", "raw") => PathBuf::from(inside),
        ("com.android.providers.downloads.documents", "downloads") => storage.join("Download"),
        ("com.android.externalstorage.documents", "primary") => storage.join(inside),
        ("com.android.externalstorage.documents", "home") => storage.join("Documents").join(inside),
        // a card or a stick
        ("com.android.externalstorage.documents", card) if is_card(card) => Path::new("/storage").join(card).join(inside),
        _ => return None,
    };
    let plain = |c: Component| matches!(c, Component::RootDir | Component::Normal(_));
    (folder.is_absolute() && folder.components().all(plain)).then(|| folder.components().collect())
}

/// `1A2B-3C4D`
fn is_card(name: &str) -> bool {
    !name.is_empty() && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
}

/// `%3A` is `:`. `None`: no text.
fn decoded(s: &str) -> Option<String> {
    let mut out = Vec::with_capacity(s.len());
    let mut bytes = s.bytes();
    while let Some(b) = bytes.next() {
        if b != b'%' {
            out.push(b);
            continue;
        }
        let digit = |b: u8| (b as char).to_digit(16);
        out.push((digit(bytes.next()?)? * 16 + digit(bytes.next()?)?) as u8);
    }
    String::from_utf8(out).ok().filter(|s| !s.contains('\0'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folders_of_android() {
        let of = |s: &str| of_tree(s, Path::new("/storage/emulated/0")).map(|p| p.display().to_string());
        let disk = "content://com.android.externalstorage.documents/tree/";
        for (address, folder) in [
            ("primary%3A", "/storage/emulated/0"),
            ("primary%3AWuselEngine", "/storage/emulated/0/WuselEngine"),
            ("primary%3ADownload%2FDie%20Siedler%20IV", "/storage/emulated/0/Download/Die Siedler IV"),
            ("primary%3AGames%2FS4/document/primary%3AGames%2FS4", "/storage/emulated/0/Games/S4"),
            ("1A2B-3C4D%3ASpiele%2F%C3%84ltere", "/storage/1A2B-3C4D/Spiele/Ältere"),
            ("1A2B-3C4D%3A", "/storage/1A2B-3C4D"),
            ("home%3AS2", "/storage/emulated/0/Documents/S2"),
        ] {
            assert_eq!(of(&format!("{disk}{address}")).as_deref(), Some(folder), "{address}");
        }
        let loads = "content://com.android.providers.downloads.documents/tree/";
        assert_eq!(of(&format!("{loads}downloads")).as_deref(), Some("/storage/emulated/0/Download"));
        assert_eq!(of(&format!("{loads}raw%3A%2Fstorage%2Femulated%2F0%2FDownload%2FS4")).as_deref(), Some("/storage/emulated/0/Download/S4"));
        // somebody else's part of the device
        let other = of_tree(&format!("{disk}primary%3AS4"), Path::new("/storage/emulated/10"));
        assert_eq!(other, Some("/storage/emulated/10/S4".into()));
        for no in [
            "",
            "file:///storage/emulated/0",
            "content://com.google.android.apps.docs.storage/tree/acc%3D1%3Bdoc%3D2",
            &format!("{loads}msd%3A42"),
            &format!("{loads}raw%3Arelative"),
            &format!("{disk}primary%3A..%2F..%2Fdata"),
            &format!("{disk}..%3Adata"),
            &format!("{disk}primary%3AS%4"),
            &format!("{disk}primary%3A%FF"),
            &format!("{disk}primary%3A%00"),
        ] {
            assert_eq!(of(no), None, "{no}");
        }
    }

    #[test]
    fn a_folder_somebody_chose() {
        let dir = std::env::temp_dir().join(format!("wusel-chosen-{}", std::process::id()));
        _ = std::fs::remove_dir_all(&dir);
        for f in ["all/IV/Gfx/2.gfx", "all/IV/Map/x", "all/II/data/map_0_z.lst", "all/II/gfx/palette/x", "part/Gfx/2.gfx", "other/x", "three/gfx/siedler3_00.dat", "three/map/x"] {
            let p = dir.join(f);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, b"").unwrap();
        }
        let of = |f: &str| games_in(&dir.join(f));
        // the folder itself, the one with all games, and one inside
        assert_eq!(of("all/IV"), [(GameId::S4, dir.join("all/IV"))]);
        assert_eq!(of("all"), [(GameId::S2, dir.join("all/II")), (GameId::S4, dir.join("all/IV"))]);
        assert_eq!(of("all/IV/Map"), [(GameId::S4, dir.join("all/IV"))]);
        assert_eq!(of("three"), [(GameId::S3, dir.join("three"))]);
        assert_eq!(of("other"), []);
        assert_eq!(of("nowhere"), []);
        // what is missing
        assert_eq!(lacks(GameId::S4, &dir.join("part")), ["Map"]);
        assert_eq!(lacks(GameId::S4, &dir.join("other")), all_parts(GameId::S4));
        assert_eq!(lacks(GameId::S2, &dir.join("part")), ["DATA", "GFX"]);
        assert!(lacks(GameId::S2, &dir.join("all/II")).is_empty());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

// SPDX-License-Identifier: GPL-3.0-or-later

//! What a copy of a game is: which edition, in which languages, and what is
//! missing in one that is only half there. For the page where the player
//! sees all copies and chooses one.

use crate::{GameId, files::entry};
use std::path::{Path, PathBuf};

/// Told by the files that shops and editions put beside the game.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Edition {
    /// Ubisoft's of 2018.
    History,
    Gog,
    /// Settlers IV with everything in archives.
    Gold,
    /// From a disc, or nobody knows.
    #[default]
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Copy {
    pub folder: PathBuf,
    pub edition: Edition,
    /// `en`, `de` …; empty if its files do not tell.
    pub languages: Vec<&'static str>,
    /// Folders and files that a whole copy has: `Snd`.
    pub lacks: Vec<&'static str>,
}

/// All copies of a game, the one in use first.
pub fn all(game: GameId) -> Vec<Copy> {
    crate::files::folders(game).into_iter().map(|f| look(game, f)).collect()
}

/// Looks at a few names, nothing is opened.
pub fn look(game: GameId, folder: PathBuf) -> Copy {
    Copy { edition: edition(&folder), languages: languages(game, &folder), lacks: lacks(game, &folder), folder }
}

/// The path with the names as they are written there.
pub(crate) fn at(folder: &Path, path: &str) -> Option<PathBuf> {
    path.split('/').try_fold(folder.to_path_buf(), |at, name| entry(&at, |n| n.eq_ignore_ascii_case(name)))
}

fn edition(folder: &Path) -> Edition {
    let has = |name: &str| at(folder, name).is_some();
    match () {
        _ if entry(folder, |n| n.starts_with("goggame-")).is_some() => Edition::Gog,
        _ if ["uplay_install.manifest", "uplay_install.state", "Exe/S4_MainR.pdb", "S4_MainR.pdb"].into_iter().any(has) => Edition::History,
        _ if has("game.lib") => Edition::Gold,
        _ => Edition::Other,
    }
}

fn languages(game: GameId, folder: &Path) -> Vec<&'static str> {
    let any = |list: &[(&'static str, &[&str])]| -> Vec<&'static str> {
        list.iter().filter(|(_, files)| files.iter().any(|f| at(folder, f).is_some())).map(|l| l.0).collect()
    };
    match game {
        GameId::S1 => any(&[("en", &["loca/SPAE.PA", "SPAE.PA"]), ("de", &["loca/SPAD.PA", "SPAD.PA"]), ("fr", &["loca/SPAF.PA", "SPAF.PA"])]),
        GameId::S2 => {
            let found = any(&[("en", &["LOCA/ENG"]), ("de", &["LOCA/GER"]), ("fr", &["LOCA/FRE"])]);
            if !found.is_empty() {
                return found;
            }
            // the older editions name the language in the ending
            let texts = at(folder, "DATA/TXT");
            let ends = |end: &str| texts.as_ref().is_some_and(|t| entry(t, |n| n.to_ascii_uppercase().ends_with(end)).is_some());
            [("en", ".ENG"), ("de", ".GER"), ("fr", ".FRE")].into_iter().filter(|l| ends(l.1)).map(|l| l.0).collect()
        }
        // (`DATA.DAT` is the language of the shop it was sold in)
        GameId::S3 if at(folder, "DATA_EN.DAT").is_some() => any(&[("en", &["DATA_EN.DAT"]), ("de", &["DATA.DAT"]), ("fr", &["DATA_FR.DAT"])]),
        GameId::S3 => Vec::new(),
        GameId::S4 => {
            let Some(texts) = at(folder, "Txt") else { return Vec::new() };
            // the numbers of its text files
            let all = [("en", 0), ("de", 1), ("fr", 2), ("es", 3), ("it", 4), ("pl", 5), ("ko", 6), ("zh", 7), ("sv", 8), ("da", 9), ("no", 10), ("hu", 11), ("he", 12), ("cs", 13), ("fi", 14), ("ru", 16), ("th", 17), ("ja", 18)];
            all.into_iter().filter(|(_, n)| entry(&texts, |f| f.eq_ignore_ascii_case(&format!("s4_texts.dat{n}"))).is_some()).map(|l| l.0).collect()
        }
        GameId::Wl => vec!["en"],
    }
}

/// What the game is recognised without, but which people would miss: sounds,
/// texts, maps.
fn lacks(game: GameId, folder: &Path) -> Vec<&'static str> {
    // name as people see it, and where it may be
    let whole: &[(&'static str, &[&str])] = match game {
        GameId::S1 => &[],
        // (WORLDS is for the player's own maps: an installation can do without)
        GameId::S2 => &[("DATA/MISSIONS", &["DATA/MISSIONS"]), ("LOCA", &["LOCA", "DATA/TXT"])],
        GameId::S3 => &[("SND", &["SND"])],
        // (the Gold Edition has the rest in an archive)
        GameId::S4 => &[
            ("Snd", &["Snd"]),
            ("GameData", &["GameData", "game.lib"]),
            ("Txt", &["Txt", "game.lib"]),
            ("S4_Main.exe", &["S4_Main.exe", "Exe/S4_Main.exe"]),
        ],
        GameId::Wl => &[("images", &["images"]), ("maps", &["maps"]), ("campaigns", &["campaigns"]), ("sound", &["sound"])],
    };
    whole.iter().filter(|(_, places)| places.iter().all(|p| at(folder, p).is_none())).map(|w| w.0).collect()
}

/// What we read of each game, as names in its folder; `*` stands for anything at the beginning or
/// the end. The rest is programs, films we cannot show, manuals and savegames of the original.
fn read_of(game: GameId) -> &'static [&'static str] {
    match game {
        GameId::S1 => &["*.PA", "loca", "snd", "save"],
        // ("Read me", and at the end the CD with its music, as GOG has it)
        GameId::S2 => &["DATA", "GFX", "LOCA", "WORLDS", "*.TXT", "*.gog", "*.ins", "*.cue"],
        GameId::S3 => &["GFX", "Map", "SND", "Theme", "DATA*.DAT", "S3/MIS_M", "S3MCD/MAP", "S3QOTA/MIS_M"],
        GameId::S4 => &[
            "Config", "GameData", "Gfx", "Map", "Menu", "Script", "Snd", "Txt", "Video", "VideoEN", "VideoFR", "game.lib", "gfx.lib",
            "S4_Main.exe", "GfxEngine.dll", "Exe/S4_Main.exe", "Exe/GfxEngine.dll", crate::lends::MORE,
        ],
        GameId::Wl => &["*"],
    }
}

/// By these one knows which edition it is.
const MARKS: [&str; 3] = ["goggame-*.info", "uplay_install.manifest", "uplay_install.state"];

/// The files and folders in this copy of a game that we read, as they are written there.
pub fn needed(game: GameId, folder: &Path) -> Vec<PathBuf> {
    let names: Vec<String> = std::fs::read_dir(folder).into_iter().flatten().flatten().filter_map(|e| e.file_name().into_string().ok()).collect();
    let mut out = Vec::new();
    for wanted in read_of(game).iter().chain(&MARKS) {
        if wanted.contains('/') {
            out.extend(at(folder, wanted).and_then(|p| Some(p.strip_prefix(folder).ok()?.to_path_buf())));
        } else {
            // (where `DATA` and `data` are two folders, both may have something)
            out.extend(names.iter().filter(|n| fits(n, wanted)).map(PathBuf::from));
        }
    }
    out.sort();
    out.dedup();
    out
}

/// The same for one file that is still packed, by its path in the folder of the game.
pub fn is_needed(game: GameId, path: &str) -> bool {
    let first = path.split('/').next().unwrap_or(path);
    read_of(game).iter().chain(&MARKS).any(|w| match w.contains('/') {
        // (a folder with all that is in it, or this file)
        true => path.get(..w.len()).is_some_and(|p| p.eq_ignore_ascii_case(w)) && matches!(path.as_bytes().get(w.len()), None | Some(b'/')),
        false => fits(first, w),
    })
}

fn fits(name: &str, wanted: &str) -> bool {
    let (name, wanted) = (name.to_lowercase(), wanted.to_lowercase());
    let Some((first, last)) = wanted.split_once('*') else { return name == wanted };
    name.len() >= first.len() + last.len() && name.starts_with(first) && name.ends_with(last)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn editions_languages_and_what_is_missing() {
        let dir = std::env::temp_dir().join(format!("wusel-copies-{}", std::process::id()));
        _ = std::fs::remove_dir_all(&dir);
        for f in [
            "he/Gfx/2.gfx", "he/Map/x", "he/Snd/x", "he/GameData/x", "he/txt/s4_texts.dat1", "he/txt/s4_texts.dat16", "he/S4_Main.exe", "he/uplay_install.state",
            "gold/Gfx/2.gfx", "gold/Map/x", "gold/game.lib", "gold/Exe/S4_Main.exe", "gold/Snd/x",
            "half/Gfx/2.gfx", "half/Map/x", "gog/data/map_0_z.lst", "gog/goggame-1.info", "gog/DATA/TXT/a.GER", "gog/WORLDS/x",
        ] {
            let p = dir.join(f);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, b"").unwrap();
        }
        let of = |game, f: &str| look(game, dir.join(f));
        let he = of(GameId::S4, "he");
        assert_eq!((he.edition, he.languages, he.lacks), (Edition::History, vec!["de", "ru"], vec![]));
        let gold = of(GameId::S4, "gold");
        assert_eq!((gold.edition, gold.lacks), (Edition::Gold, vec![]));
        let half = of(GameId::S4, "half");
        assert_eq!((half.edition, half.lacks), (Edition::Other, vec!["Snd", "GameData", "Txt", "S4_Main.exe"]));
        let gog = of(GameId::S2, "gog");
        assert_eq!(gog.edition, Edition::Gog);
        assert!(gog.lacks.contains(&"DATA/MISSIONS") && !gog.lacks.contains(&"WORLDS"));
        let read = |game, f: &str| needed(game, &dir.join(f)).iter().map(|p| p.display().to_string().replace('\\', "/")).collect::<Vec<_>>();
        assert_eq!(read(GameId::S4, "he"), ["GameData", "Gfx", "Map", "S4_Main.exe", "Snd", "txt", "uplay_install.state"]);
        assert_eq!(read(GameId::S4, "gold"), ["Exe/S4_Main.exe", "Gfx", "Map", "Snd", "game.lib"]);
        if cfg!(target_os = "linux") {
            // (written in two ways: Windows has one folder of it)
            assert_eq!(read(GameId::S2, "gog"), ["DATA", "WORLDS", "data", "goggame-1.info"]);
        }
        assert!(fits("SETTLERS2.gog", "*.GOG") && fits("data_en.dat", "DATA*.DAT") && !fits("data.txt", "DATA*.DAT") && !fits("Map2", "Map"));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

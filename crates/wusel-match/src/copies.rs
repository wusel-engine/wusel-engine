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

/// This place in a copy as it is written there, as far as it is there: `s3/` beside `S3/` would be two folders where
/// that makes a difference.
pub fn as_written(copy: &Path, place: &Path) -> PathBuf {
    let mut full = copy.to_path_buf();
    for part in place {
        full = part.to_str().and_then(|p| entry(&full, |n| n.eq_ignore_ascii_case(p))).unwrap_or_else(|| full.join(part));
    }
    full.strip_prefix(copy).map_or_else(|_| place.into(), Path::to_path_buf)
}

/// The path with the names as they are written there.
pub fn at(folder: &Path, path: &str) -> Option<PathBuf> {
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
            let found: Vec<_> = [("en", ".ENG"), ("de", ".GER"), ("fr", ".FRE")].into_iter().filter(|l| ends(l.1)).map(|l| l.0).collect();
            if !found.is_empty() {
                return found;
            }
            let own = wusel_formats_s2::text::own_language(folder);
            [("pl", "POL"), ("it", "ITA"), ("es", "SPA")].into_iter().filter(|l| own.as_deref() == Some(l.1)).map(|l| l.0).collect()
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
/// the end of the last one. The rest is programs and savegames of the original. Whatever is read of a game has
/// to be here or in [`beside_of`], or our copies of it lack it: the tests of all who read ask [`is_needed`].
fn read_of(game: GameId) -> &'static [&'static str] {
    match game {
        // (the programs of the first two: for the icon of the History Edition in them)
        GameId::S1 => &["*.PA", "loca", "snd", "save", "Siedler1.exe"],
        // ("Read me", and at the end the CD with its music, as GOG has it)
        GameId::S2 => &["DATA", "GFX", "LOCA", "WORLDS", "*.TXT", "*.gog", "*.ins", "*.cue", "TS2.exe"],
        // (the music is in the one folder or, as GOG has it, in the other)
        GameId::S3 => &["GFX", "Map", "SND", "Theme", "MUSIC", "DATA*.DAT", "S3/MIS_M", "S3MCD/MAP", "S3QOTA/MIS_M"],
        GameId::S4 => &[
            "Config", "GameData", "Gfx", "Map", "Menu", "Script", "Snd", "Txt", "Video", "VideoEN", "VideoDE", "VideoFR", "game.lib", "gfx.lib",
            "S4_Main.exe", "GfxEngine.dll", "Exe/S4_Main.exe", "Exe/GfxEngine.dll", crate::lends::MORE,
            // (keys that somebody has set in Settlers United)
            "Plugins/HotkeysConfig/default.json",
        ],
        GameId::Wl => &["*"],
    }
}

/// Where the manuals lie, in whichever game and edition.
const MANUALS: [&str; 6] = ["*.pdf", "Manual/*.pdf", "Handbook/english/*.pdf", "Handbook/french/*.pdf", "Handbook/french/Manual/*.pdf", "Handbuch/*.pdf"];

/// The manual of III as pages for a browser, a folder for each language: the History Edition has it like that. In GOG's
/// folder `MANUAL` the pages are in English, and nobody needs them beside its PDF: the names in it tell.
const PAGES: [(&str, &str, &str); 3] = [("de", "MANUAL", "E_ALLG"), ("en", "MANUAL_EN", "EC_BASIC"), ("fr", "MANUAL_FR", "EC_BASIC")];
/// What begins the pages, with the contents beside them.
const FIRST_PAGE: &str = "FR_START.HTM";

/// The folder with these pages.
fn pages_in(game: GameId, folder: &Path, (_, place, known): (&str, &str, &str)) -> Option<PathBuf> {
    at(folder, place).filter(|p| game == GameId::S3 && at(p, known).is_some())
}

/// The first page of the manual in this language (`de`, `en`, `fr`), if this copy has it as pages.
pub fn manual_pages(game: GameId, folder: &Path, language: &str) -> Option<PathBuf> {
    let pages = PAGES.into_iter().find(|p| p.0 == language)?;
    at(&pages_in(game, folder, pages)?, FIRST_PAGE)
}

/// Its folder has pages in another language than ours of this name: they are never mixed.
pub(crate) fn other_pages(folder: &Path, place: &str) -> bool {
    let known = PAGES.iter().find(|p| p.1.eq_ignore_ascii_case(place));
    known.is_some_and(|p| at(folder, p.1).is_some_and(|f| at(&f, FIRST_PAGE).is_some() && at(&f, p.2).is_none()))
}

/// A page or one of its pictures, and no program that lies beside them.
fn is_page(name: &str) -> bool {
    let name = name.to_lowercase();
    name == "readme.txt" || [".htm", ".html", ".gif", ".jpg", ".jpeg"].iter().any(|e| name.ends_with(e))
}

/// All files of these pages, as they are written there.
fn page_files(game: GameId, folder: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut open: Vec<PathBuf> = PAGES.into_iter().filter_map(|p| pages_in(game, folder, p)).collect();
    while let Some(at) = open.pop() {
        for e in std::fs::read_dir(&at).into_iter().flatten().flatten() {
            let path = e.path();
            if path.is_dir() {
                open.push(path);
            } else if e.file_name().to_str().is_some_and(is_page) {
                out.extend(path.strip_prefix(folder).map(Path::to_path_buf));
            }
        }
    }
    out.sort();
    out
}

/// Films, spoken briefings, recorded music and manuals: read as well, but nothing that the rules go by, so a copy
/// can get them later ([`crate::lends::left_out`]).
fn beside_of(game: GameId) -> &'static [&'static str] {
    match game {
        GameId::S1 => &["intro.wmv"],
        // (how the music sounds on a sound card, the CD as other programs write it, and what somebody has recorded)
        GameId::S2 => &["VIDEO", "DRIVERS/SETT_SND.*", "*.bin", "*.img", "*.mp3", "*.ogg"],
        GameId::S3 => &["S3/ADD", "S3/MIS_V", "S3QOTA/ADD", "S3QOTA/MIS_V"],
        GameId::S4 | GameId::Wl => &[],
    }
}

/// By these one knows which edition it is; the first is its picture.
const MARKS: [&str; 4] = ["goggame-*.ico", "goggame-*.info", "uplay_install.manifest", "uplay_install.state"];

/// The files and folders in this copy of a game that we read, as they are written there.
pub fn needed(game: GameId, folder: &Path) -> Vec<PathBuf> {
    let mut all = found(folder, read_of(game).iter().chain(&MARKS).chain(beside_of(game)).chain(&MANUALS));
    all.extend(page_files(game, folder));
    all
}

/// Of them, films, spoken briefings, recorded music and manuals.
pub(crate) fn beside(game: GameId, folder: &Path) -> Vec<PathBuf> {
    let mut all = found(folder, beside_of(game).iter().chain(&MANUALS));
    all.extend(page_files(game, folder));
    all
}

/// Of them, the manuals.
pub(crate) fn manuals(game: GameId, folder: &Path) -> Vec<PathBuf> {
    let mut all = found(folder, MANUALS.iter());
    all.extend(page_files(game, folder));
    all
}

fn found<'a>(folder: &Path, wanted: impl Iterator<Item = &'a &'a str>) -> Vec<PathBuf> {
    let names = |f: &Path| -> Vec<String> { std::fs::read_dir(f).into_iter().flatten().flatten().filter_map(|e| e.file_name().into_string().ok()).collect() };
    let top = names(folder);
    let mut out = Vec::new();
    for wanted in wanted {
        match wanted.rsplit_once('/') {
            Some((place, last)) => {
                let Some(at) = at(folder, place) else { continue };
                let Ok(within) = at.strip_prefix(folder) else { continue };
                out.extend(names(&at).iter().filter(|n| fits(n, last)).map(|n| within.join(n)));
            }
            // (where `DATA` and `data` are two folders, both may have something)
            None => out.extend(top.iter().filter(|n| fits(n, wanted)).map(PathBuf::from)),
        }
    }
    out.sort();
    out.dedup();
    out
}

/// The same for one file, by its path in the folder of the game: one that is still packed, or one that somebody is about
/// to read.
pub fn is_needed(game: GameId, path: &str) -> bool {
    // (a folder with all that is in it, or this file)
    let is_in = |wanted: &&str| path.split('/').count() >= wanted.split('/').count() && wanted.split('/').zip(path.split('/')).all(|(w, p)| fits(p, w));
    let of_pages = |(place, rest): (&str, &str)| PAGES.iter().any(|p| p.1.eq_ignore_ascii_case(place)) && rest.rsplit('/').next().is_some_and(is_page);
    let is_page = game == GameId::S3 && path.split_once('/').is_some_and(of_pages);
    is_page || read_of(game).iter().chain(&MARKS).chain(beside_of(game)).chain(&MANUALS).any(is_in)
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
            "half/Gfx/2.gfx", "half/Map/x", "gog/data/map_0_z.lst", "gog/goggame-1.info", "gog/goggame-1.ico", "gog/DATA/TXT/a.GER", "gog/WORLDS/x",
            "pol/DATA/MAP_0_Z.LST", "pol/DATA/TXT/ONGAME.POL",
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
        assert_eq!(of(GameId::S2, "pol").languages, ["pl"]);
        let read = |game, f: &str| needed(game, &dir.join(f)).iter().map(|p| p.display().to_string().replace('\\', "/")).collect::<Vec<_>>();
        assert_eq!(read(GameId::S4, "he"), ["GameData", "Gfx", "Map", "S4_Main.exe", "Snd", "txt", "uplay_install.state"]);
        assert_eq!(read(GameId::S4, "gold"), ["Exe/S4_Main.exe", "Gfx", "Map", "Snd", "game.lib"]);
        if cfg!(target_os = "linux") {
            // (written in two ways: Windows has one folder of it)
            assert_eq!(read(GameId::S2, "gog"), ["DATA", "WORLDS", "data", "goggame-1.ico", "goggame-1.info"]);
        }
        for (game, yes) in [(GameId::S1, "intro.wmv"), (GameId::S2, "video/INTRO_GE.avi"), (GameId::S2, "Drivers/sett_snd.opl"), (GameId::S3, "S3/MIS_V/R/EN/SRGS01.WAV"), (GameId::S3, "s3/mis_m/r/r1.map"), (GameId::S4, "Handbuch/Gold.pdf"), (GameId::S4, "Exe/S4_Main.exe")] {
            assert!(is_needed(game, yes), "{yes}");
        }
        for (game, no) in [(GameId::S1, "INTRO.EXE"), (GameId::S2, "DRIVERS/SETSOUND.EXE"), (GameId::S3, "S3"), (GameId::S3, "S3/ADDITIONAL/x"), (GameId::S3, "S3.EXE"), (GameId::S4, "Handbuch/tips.html"), (GameId::S4, "Exe/S4_Editor.exe")] {
            assert!(!is_needed(game, no), "{no}");
        }
        assert!(fits("SETTLERS2.gog", "*.GOG") && fits("data_en.dat", "DATA*.DAT") && !fits("data.txt", "DATA*.DAT") && !fits("Map2", "Map"));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

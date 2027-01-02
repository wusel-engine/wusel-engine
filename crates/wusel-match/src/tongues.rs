// SPDX-License-Identifier: GPL-3.0-or-later

//! Films and voices that the editions of a game have in different languages under the same names.
//!
//! The History Edition has German in the plain folder and the others in folders beside it
//! (`Video`, `VideoEN`, `VideoFR`); other editions have one language, theirs, in the plain folder.
//! So a file that is there already may still be missing in another language. What the plain folder
//! speaks is found out from the files themselves, never from which edition was there first. Where
//! another language has the plain folder, German gets one of its own (`VideoDE`), which only our
//! copies have.

use crate::GameId;
use crate::copies::at;
use crate::lends::{Files, names_in, same};
use std::path::{Path, PathBuf};

/// The numbers of the languages in Settlers IV.
const ENGLISH: u32 = 0;
const GERMAN: u32 = 1;
const FRENCH: u32 = 2;

/// Folders with the same files in several languages.
struct Set {
    plain: &'static str,
    /// Those for one language, in the order of their numbers.
    beside: [&'static str; 3],
    /// A language is there as a whole or not at all: its files have other names in each.
    whole: bool,
}

const VOICES: Set = Set { plain: "Snd/Campaign", beside: ["Snd/CampaignEN", "Snd/CampaignDE", "Snd/CampaignFR"], whole: false };

fn sets(game: GameId) -> &'static [Set] {
    match game {
        GameId::S4 => &[Set { plain: "Video", beside: ["VideoEN", "VideoDE", "VideoFR"], whole: true }, VOICES],
        GameId::S3 => &[
            Set { plain: "S3/ADD/001", beside: ["S3/ADD/001/EN", "S3/ADD/001/DE", "S3/ADD/001/FR"], whole: true },
            Set { plain: "S3QOTA/ADD/1", beside: ["S3QOTA/ADD/1/EN", "S3QOTA/ADD/1/DE", "S3QOTA/ADD/1/FR"], whole: true },
            // (who reads the briefings aloud)
            Set { plain: "S3/MIS_V/R", beside: ["S3/MIS_V/R/EN", "S3/MIS_V/R/DE", "S3/MIS_V/R/FR"], whole: false },
            Set { plain: "S3/MIS_V/E", beside: ["S3/MIS_V/E/EN", "S3/MIS_V/E/DE", "S3/MIS_V/E/FR"], whole: false },
            Set { plain: "S3/MIS_V/A", beside: ["S3/MIS_V/A/EN", "S3/MIS_V/A/DE", "S3/MIS_V/A/FR"], whole: false },
            Set { plain: "S3QOTA/MIS_V/Z", beside: ["S3QOTA/MIS_V/Z/EN", "S3QOTA/MIS_V/Z/DE", "S3QOTA/MIS_V/Z/FR"], whole: false },
            Set { plain: "S3QOTA/MIS_V/G", beside: ["S3QOTA/MIS_V/G/EN", "S3QOTA/MIS_V/G/DE", "S3QOTA/MIS_V/G/FR"], whole: false },
        ],
        _ => &[],
    }
}

/// The folders with spoken briefings of Settlers III in all languages.
pub(crate) fn voices_of_3() -> impl Iterator<Item = &'static str> {
    sets(GameId::S3).iter().filter(|set| !set.whole).flat_map(|set| [set.plain].into_iter().chain(set.beside))
}

fn is_same(a: &Path, b: &Path) -> bool {
    let size = |p: &Path| std::fs::metadata(p).ok().filter(|m| m.is_file()).map(|m| m.len());
    size(a).zip(size(b)).is_some_and(|(x, y)| x == y && same(a, b, x))
}

/// Most files of `folder` are in `plain`, too, under whatever name. (Not all: a few films have no
/// words and are the same in every language.)
fn mostly_in(folder: &Path, plain: &Path) -> bool {
    let files = |f: &Path| names_in(f).into_iter().map(|n| f.join(n)).filter(|p| p.is_file()).collect::<Vec<_>>();
    let (wanted, there) = (files(folder), files(plain));
    let found = wanted.iter().filter(|w| there.iter().any(|t| is_same(w, t))).count();
    found * 2 > wanted.len()
}

/// The language of a plain folder: `None` if nobody knows. `copies`: its own copy and all others.
fn spoken(set: &Set, plain: &Path, copies: &[&Path]) -> Option<u32> {
    let folders = |n: u32| copies.iter().filter_map(move |c| at(c, set.beside[n as usize]));
    if let Some(n) = [ENGLISH, GERMAN, FRENCH].into_iter().find(|n| folders(*n).any(|f| mostly_in(&f, plain))) {
        return Some(n);
    }
    // (with others beside it and none for German, that is what it has: the History Edition)
    let is_german = |copy: &Path, folder: &Path| {
        let has = |n: u32| at(copy, set.beside[n as usize]);
        has(GERMAN).is_none() && has(ENGLISH).is_some_and(|e| !mostly_in(&e, folder))
    };
    let german = copies.iter().filter_map(|c| Some((c, at(c, set.plain)?))).any(|(c, f)| is_german(c, &f) && (f == plain || mostly_in(&f, plain)));
    german.then_some(GERMAN)
}

/// Whether this copy has its films in German.
pub(crate) fn films_in_german(game: GameId, copy: &Path) -> bool {
    sets(game).first().is_some_and(|set| at(copy, set.beside[GERMAN as usize]).is_some() || at(copy, set.plain).is_some_and(|p| spoken(set, &p, &[copy]) == Some(GERMAN)))
}

/// Of what is planned for this copy (`out`), what its plain folder has already in that language goes;
/// what others have in the plain folder in another language comes, into the folder of that.
pub(crate) fn complete(game: GameId, used: &Path, others: &[PathBuf], out: &mut Vec<Files>) {
    let copies: Vec<&Path> = [used].into_iter().chain(others.iter().map(PathBuf::as_path)).collect();
    for set in sets(game) {
        // (it may be on its way only now)
        let coming = |out: &[Files], to: &str| out.iter().find(|f| f.to == Path::new(to)).map(|f| f.from.clone());
        let Some(own) = at(used, set.plain).or_else(|| coming(out, set.plain)) else { continue };
        let language = spoken(set, &own, &copies);
        if let Some(n) = language {
            // (films have other names in each language)
            let known = |f: &Path| if set.whole { names_in(&own).iter().any(|o| is_same(&own.join(o), f)) } else { f.file_name().is_some_and(|n| is_same(&own.join(n), f)) };
            for f in out.iter_mut().filter(|f| f.to == Path::new(set.beside[n as usize])) {
                let from = f.from.clone();
                f.names.retain(|n| !known(&from.join(n)));
            }
        }
        for other in others {
            let Some(from) = at(other, set.plain).filter(|f| *f != own) else { continue };
            let Some(n) = spoken(set, &from, &copies).filter(|n| Some(*n) != language) else { continue };
            // files with the plain name that are of this language do not belong into the plain folder
            out.iter_mut().filter(|f| f.from == from && f.to == Path::new(set.plain)).for_each(|f| f.names.clear());
            let to = set.beside[n as usize];
            let there = at(used, to);
            let planned: Vec<PathBuf> = out.iter().filter(|f| f.to == Path::new(to)).flat_map(|f| f.names.clone()).collect();
            if set.whole && (there.is_some() || !planned.is_empty()) {
                continue;
            }
            let is_there = |n: &PathBuf| planned.contains(n) || there.as_ref().is_some_and(|t| n.to_str().is_some_and(|n| at(t, n).is_some()));
            let names: Vec<PathBuf> = names_in(&from).into_iter().filter(|n| from.join(n).is_file() && !is_there(n) && !is_same(&own.join(n), &from.join(n))).collect();
            if !names.is_empty() {
                out.push(Files { from, names, to: to.into() });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lends::files_of;
    use std::collections::BTreeMap;

    type Copy = BTreeMap<String, String>;

    /// Contents of one length: only what is in their middle tells them apart.
    fn made(dir: &Path, name: &str, files: &[(&str, &str)]) -> PathBuf {
        for (f, what) in files {
            let p = dir.join(name).join(f);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, format!("{what:.^24}")).unwrap();
        }
        dir.join(name)
    }

    fn filled(dir: &Path, name: &str, first: &Path, other: &Path) -> (PathBuf, Copy) {
        let to = dir.join(name);
        let bring = |from: &Path, n: &Path, place: PathBuf| {
            std::fs::create_dir_all(place.parent().unwrap()).unwrap();
            assert!(!place.exists(), "{}", place.display());
            std::fs::copy(from.join(n), place).unwrap();
        };
        fn all(f: &Path, out: &mut Vec<PathBuf>) {
            for e in std::fs::read_dir(f).unwrap().flatten().map(|e| e.path()) {
                if e.is_dir() { all(&e, out) } else { out.push(e) }
            }
        }
        let mut own = Vec::new();
        all(first, &mut own);
        own.iter().for_each(|f| bring(first, f.strip_prefix(first).unwrap(), to.join(f.strip_prefix(first).unwrap())));
        for f in files_of(GameId::S4, &to, &[other.into()]) {
            f.names.iter().for_each(|n| bring(&f.from, n, to.join(&f.to).join(n)));
        }
        assert_eq!(files_of(GameId::S4, &to, &[other.into()]), [], "it lacks nothing now");
        let mut own = Vec::new();
        all(&to, &mut own);
        let text = |p: &PathBuf| std::fs::read_to_string(p).unwrap().trim_matches('.').to_string();
        let there = own.iter().map(|p| (p.strip_prefix(&to).unwrap().display().to_string().replace('\\', "/"), text(p))).collect();
        (to, there)
    }

    /// An edition with one language and the one with several: whichever was first, afterwards every
    /// film and voice is there in every language, and what is the same only once.
    #[test]
    fn both_languages_stay_in_either_order() {
        let dir = std::env::temp_dir().join(format!("wusel-tongues-{}", std::process::id()));
        _ = std::fs::remove_dir_all(&dir);
        let gold = made(&dir, "gold", &[
            ("Video/Intro.bik", "intro en"), ("Video/Extro.bik", "extro en"), ("Video/Cut1.bik", "no words"),
            ("Snd/Campaign/dark01.mp3", "dark en"), ("Snd/Campaign/AO_maya1.mp3", "add-on en"),
        ]);
        let he = made(&dir, "he", &[
            ("Video/Intro.bik", "intro de"), ("Video/Extro.bik", "extro de"), ("Video/Cut1.bik", "no words"),
            ("VideoEN/Intro_US.bik", "intro en"), ("VideoEN/extro_US.bik", "extro en"), ("VideoEN/Cut01.bik", "no words"),
            ("VideoFR/Intro.bik", "intro fr"), ("VideoFR/Extro.bik", "extro fr"),
            ("Snd/Campaign/dark01.mp3", "dark de"), ("Snd/Campaign/AO_maya1.mp3", "add-on de"), ("Snd/CampaignEN/dark01.mp3", "dark en"),
        ]);
        let (one, from_gold) = filled(&dir, "one", &gold, &he);
        let (two, from_he) = filled(&dir, "two", &he, &gold);
        let words = |c: &Copy| c.values().filter(|v| *v != "no words").cloned().collect::<std::collections::BTreeSet<_>>();
        assert_eq!(words(&from_gold), words(&from_he));
        assert_eq!(words(&from_he).len(), 10);
        let has = |c: &Copy, all: &[(&str, &str)]| all.iter().for_each(|(p, what)| assert_eq!(c.get(*p).map(String::as_str), Some(*what), "{p}"));
        has(&from_gold, &[("Video/Intro.bik", "intro en"), ("VideoDE/Intro.bik", "intro de"), ("VideoFR/Intro.bik", "intro fr"), ("Snd/CampaignDE/dark01.mp3", "dark de"), ("Snd/CampaignDE/AO_maya1.mp3", "add-on de")]);
        has(&from_he, &[("Video/Intro.bik", "intro de"), ("VideoEN/Intro_US.bik", "intro en"), ("Snd/CampaignEN/AO_maya1.mp3", "add-on en")]);
        // nothing twice: what Gold has in its plain folder does not come again beside it
        assert!(!from_gold.keys().any(|k| k.starts_with("VideoEN") || k.starts_with("Snd/CampaignEN") || k == "VideoDE/Cut1.bik"), "{from_gold:?}");
        assert!([&one, &two, &he].iter().all(|c| films_in_german(GameId::S4, c)) && !films_in_german(GameId::S4, &gold));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// The briefings of Settlers III: the edition with one language gets the others beside its own, and the one with
    /// several lacks nothing.
    #[test]
    fn voices_of_settlers_3() {
        let dir = std::env::temp_dir().join(format!("wusel-tongues-3-{}", std::process::id()));
        _ = std::fs::remove_dir_all(&dir);
        let gog = made(&dir, "gog", &[("S3/MIS_V/R/SRGS01.WAV", "one en"), ("S3/MIS_V/R/SRGS02.WAV", "two en")]);
        let he = made(&dir, "he", &[
            ("S3/MIS_V/R/SRGS01.WAV", "one de"), ("S3/MIS_V/R/SRGS02.WAV", "two de"),
            ("S3/MIS_V/R/EN/SRGS01.WAV", "one en"), ("S3/MIS_V/R/EN/SRGS02.WAV", "two en"),
            ("S3/MIS_V/R/FR/SRGS01.WAV", "one fr"), ("S3/MIS_V/R/FR/SRGS02.WAV", "two fr"),
        ]);
        let both = || vec![PathBuf::from("SRGS01.WAV"), "SRGS02.WAV".into()];
        let mut lacks = files_of(GameId::S3, &gog, &[he.clone()]);
        lacks.sort_by(|a, b| a.to.cmp(&b.to));
        assert_eq!(lacks, [
            Files { from: he.join("S3/MIS_V/R"), names: both(), to: "S3/MIS_V/R/DE".into() },
            Files { from: he.join("S3/MIS_V/R/FR"), names: both(), to: "S3/MIS_V/R/FR".into() },
        ]);
        assert!(lacks.iter().all(|f| f.kind() == crate::lends::Kind::Sounds));
        assert_eq!(files_of(GameId::S3, &he, &[gog]), []);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A copy that an older version has completed: English twice, and German still missing.
    #[test]
    fn what_was_completed_before_gets_german() {
        let dir = std::env::temp_dir().join(format!("wusel-tongues-old-{}", std::process::id()));
        _ = std::fs::remove_dir_all(&dir);
        let old = made(&dir, "old", &[("Video/Intro.bik", "intro en"), ("VideoEN/Intro_US.bik", "intro en"), ("VideoFR/Intro.bik", "intro fr")]);
        let he = made(&dir, "he", &[("Video/Intro.bik", "intro de"), ("VideoEN/Intro_US.bik", "intro en"), ("VideoFR/Intro.bik", "intro fr")]);
        assert!(!films_in_german(GameId::S4, &old));
        let lacks = files_of(GameId::S4, &old, &[he.clone()]);
        assert_eq!(lacks, [Files { from: he.join("Video"), names: vec!["Intro.bik".into()], to: "VideoDE".into() }]);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

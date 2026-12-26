// SPDX-License-Identifier: GPL-3.0-or-later

//! What the copy in use lacks and another copy of the same game has: the music
//! of the CD, films and texts in another language, maps. It is read from that
//! copy then. Never anything the rules go by: numbers and pictures are always
//! those of one copy.

use crate::copies::at;
use crate::files::{entry, folder, folders};
use crate::GameId;
use std::collections::{HashMap, HashSet};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use wusel_formats::text::{Language, Texts};
use wusel_formats::{exe::Pe, install};

static OFF: AtomicBool = AtomicBool::new(false);

/// Whether other copies are read at all: an option of the player.
pub fn join(on: bool) {
    OFF.store(!on, Ordering::Relaxed);
}

/// In a copy of ours that is to stand alone: texts of another edition, with the program that knows
/// their names.
pub const MORE: &str = "From another edition";

/// The copies that may lend something; of others than the one in use none if the player does not
/// want it.
fn others(game: GameId) -> Vec<PathBuf> {
    let own = folder(game).map(|f| f.join(MORE)).filter(|f| game == GameId::S4 && f.is_dir());
    let off = OFF.load(Ordering::Relaxed);
    real_others(game).into_iter().filter(|_| !off).chain(own).collect()
}

/// Whether they are read or not.
fn real_others(game: GameId) -> Vec<PathBuf> {
    // (Widelands is one whole; of Settlers I every copy has the same)
    if matches!(game, GameId::S1 | GameId::Wl) { Vec::new() } else { folders(game).into_iter().skip(1).collect() }
}

/// Folders with a game's maps for free play, and whether they are for the player's own.
pub const fn map_folders(game: GameId) -> &'static [(&'static str, bool)] {
    match game {
        GameId::S1 => &[],
        GameId::S2 => &[("DATA/MAPS3", false), ("DATA/MAPS4", false), ("WORLDS", true)],
        GameId::S3 => &[("Map/MULTI", false), ("Map/SINGLE", false), ("Map/User", true)],
        GameId::Wl => &[("maps", false)],
        GameId::S4 => &[("Map/Singleplayer", false), ("Map/Multiplayer", false), ("Map/User", true)],
    }
}

// ---- music ----

/// The copy whose music is played: the one in use, unless only another has the CD or any at all.
pub fn music(game: GameId) -> Option<PathBuf> {
    let used = folder(game)?;
    best_music(game, &used, &others(game)).or(Some(used))
}

fn best_music(game: GameId, used: &Path, others: &[PathBuf]) -> Option<PathBuf> {
    let own = music_in(game, used);
    others.iter().map(|o| (music_in(game, o), o)).filter(|m| m.0 > own).max_by(|a, b| a.0.cmp(&b.0).then(std::cmp::Ordering::Greater)).map(|m| m.1.clone())
}

/// 2: from the CD.
fn music_in(game: GameId, copy: &Path) -> u8 {
    let ending = |of: &[&str]| entry(copy, |n| of.iter().any(|e| n.to_ascii_lowercase().ends_with(e))).is_some();
    match game {
        GameId::S2 if ending(&[".ins", ".cue"]) && ending(&[".gog", ".bin", ".img"]) => 2,
        GameId::S2 => ["DATA/music", "DATA/SOUNDDAT/SNG"].iter().any(|p| at(copy, p).is_some()) as u8,
        GameId::S3 => at(copy, "Theme/Track02.mp3").is_some() as u8,
        _ => 0,
    }
}

/// The files of it, as they are written there.
fn music_files(game: GameId, copy: &Path) -> Vec<PathBuf> {
    match game {
        GameId::S2 if music_in(game, copy) == 2 => {
            let names = std::fs::read_dir(copy).into_iter().flatten().flatten().filter_map(|e| e.file_name().into_string().ok());
            let is_cd = |n: &String| [".ins", ".cue", ".gog", ".bin", ".img"].iter().any(|e| n.to_ascii_lowercase().ends_with(e));
            names.filter(is_cd).map(PathBuf::from).collect()
        }
        _ => Vec::new(),
    }
}

// ---- films ----

/// Folders of Settlers IV where films are looked for, in this order: first where they are in the
/// player's language (`number`), then the copy in use.
pub fn films(used: &Path, number: u32) -> Vec<PathBuf> {
    let mut all = vec![used.to_path_buf()];
    all.extend(others(GameId::S4));
    films_first(all, number)
}

fn films_first(mut all: Vec<PathBuf>, number: u32) -> Vec<PathBuf> {
    all.sort_by_key(|copy| !speaks(copy, number));
    all
}

/// Its films are in this language. (`Video` alone is in the language of the shop: nobody knows.)
fn speaks(copy: &Path, number: u32) -> bool {
    let has = |name: &str| at(copy, name).is_some();
    match number {
        1 => has("Video") && has("VideoEN"),
        2 => has("VideoFR"),
        _ => has("VideoEN"),
    }
}

// ---- texts ----

/// The names of Settlers IV's texts in the order of their numbers.
fn text_names(copy: &Path) -> Vec<String> {
    let exe = install::exe_path(copy).and_then(|p| std::fs::read(p).ok()).unwrap_or_default();
    Pe::parse(&exe).ok().and_then(|pe| pe.name_table("AO_BONUS_BRIEFING_01")).unwrap_or_default()
}

/// Its texts in this language. (`resolve`: the Gold Edition has them in an archive.)
fn text_file(copy: &Path, number: u32) -> Option<PathBuf> {
    let name = format!("s4_texts.dat{number}");
    at(copy, &format!("Txt/{name}")).or_else(|| Some(install::resolve(&copy.join("Txt").join(name))).filter(|p| p.is_file()))
}

/// The copy that has Settlers IV's texts in a language the one in use lacks.
fn texts_from(used: &Path, others: &[PathBuf], number: u32) -> Option<PathBuf> {
    if text_file(used, number).is_some() {
        return None;
    }
    others.iter().find(|o| text_file(o, number).is_some()).cloned()
}

/// Settlers IV's texts and their names, numbered as in the copy in use: what it does not have in
/// this language is taken from a copy that does. (The numbers differ between the editions, the
/// names do not.)
pub fn texts(used: &Path, language: Language) -> (Option<Texts>, Vec<String>) {
    install::prepare_archives(used);
    let names = text_names(used);
    if names.is_empty() {
        // tabs, build buttons and named texts all need these names
        log::error!("no text names: S4_Main.exe missing or unreadable in {}", used.display());
    }
    let own = at(used, "Txt").or_else(|| Some(install::resolve(&used.join("Txt"))).filter(|f| f.is_dir()));
    let mut texts = own.and_then(|f| Texts::load(&f, language, names.clone()).inspect_err(|e| log::warn!("{}: {e}", f.display())).ok());
    if let (Some(texts), false) = (&mut texts, names.is_empty())
        && let Some(other) = texts_from(used, &others(GameId::S4), language.0)
        && let Some(file) = text_file(&other, language.0)
    {
        match texts.overlay(&file, language, &text_names(&other)) {
            Ok(n) => log::info!("{n} texts from {}", file.display()),
            Err(e) => log::warn!("{}: {e}", file.display()),
        }
    }
    (texts, names)
}

// ---- maps ----

/// A map that only another copy has.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Map {
    pub copy: PathBuf,
    /// Its folder, as it is written in [`map_folders`].
    pub folder: &'static str,
    pub path: PathBuf,
    pub own: bool,
}

/// The maps that other copies of the game have and the one in use lacks: neither under this name
/// nor under another (the editions name the same map in their own language).
pub fn maps(game: GameId) -> Vec<Map> {
    match (folder(game), others(game)) {
        (Some(used), others) if !others.is_empty() => maps_of(game, &used, &others),
        _ => Vec::new(),
    }
}

fn maps_of(game: GameId, used: &Path, others: &[PathBuf]) -> Vec<Map> {
    let mut names = HashSet::new();
    let mut sizes: HashMap<u64, Vec<PathBuf>> = HashMap::new();
    let mut out = Vec::new();
    for copy in [used].into_iter().chain(others.iter().map(PathBuf::as_path)) {
        for (folder, own) in map_folders(game) {
            let Some(place) = at(copy, folder) else { continue };
            for (path, size) in map_files(game, &place) {
                let name = path.file_name().unwrap_or_default().to_string_lossy().to_lowercase();
                let twins = sizes.entry(size).or_default();
                let known = names.contains(&name) || (copy != used && twins.iter().any(|t| same(t, &path, size)));
                if copy != used && !known {
                    out.push(Map { copy: copy.into(), folder, path: path.clone(), own: *own });
                }
                if !known {
                    twins.push(path);
                }
                names.insert(name);
            }
        }
    }
    out
}

/// So many maps of one folder are looked at.
const MANY: usize = 5000;

fn map_files(game: GameId, folder: &Path) -> Vec<(PathBuf, u64)> {
    let endings: &[&str] = match game {
        GameId::S2 => &["wld", "swd"],
        _ => &["map", "edm"],
    };
    let is_map = |p: &PathBuf| p.extension().and_then(|e| e.to_str()).is_some_and(|e| endings.iter().any(|w| e.eq_ignore_ascii_case(w)));
    let files = std::fs::read_dir(folder).into_iter().flatten().flatten().take(MANY).map(|e| e.path()).filter(is_map);
    let mut files: Vec<_> = files.filter_map(|p| Some((std::fs::metadata(&p).ok().filter(|m| m.is_file())?.len(), p))).map(|(n, p)| (p, n)).collect();
    files.sort();
    files
}

/// Two maps of one size are the same if they agree in a piece in the middle: at the beginning is
/// their title, in the language of the edition.
fn same(a: &Path, b: &Path, size: u64) -> bool {
    const PIECE: u64 = 8192;
    let middle = |p: &Path| -> std::io::Result<Vec<u8>> {
        let (mut f, mut piece) = (std::fs::File::open(p)?, Vec::new());
        f.seek(SeekFrom::Start(size / 2))?;
        f.take(PIECE).read_to_end(&mut piece)?;
        Ok(piece)
    };
    middle(a).ok().zip(middle(b).ok()).is_some_and(|(a, b)| a == b)
}

/// A file of a mission that the copy in use lacks. Not for Settlers II, whose missions are more
/// than one file.
pub fn mission(game: GameId, name: &str) -> Option<PathBuf> {
    if game == GameId::S2 {
        return None;
    }
    let of = |copy: &PathBuf| at(copy, name).or_else(|| Some(install::resolve(&copy.join(name))).filter(|p| p.is_file()));
    others(game).iter().find_map(of)
}

// ---- for people, and for whoever puts both together ----

/// What a copy that is not in use lends.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Lent {
    pub music: bool,
    pub films: bool,
    pub texts: bool,
    pub maps: usize,
}

/// What is read from each other copy, in the player's language (its number in Settlers IV).
pub fn lent(game: GameId, number: u32) -> Vec<(PathBuf, Lent)> {
    let (Some(used), others) = (folder(game), others(game)) else { return Vec::new() };
    lent_by(game, &used, others, number)
}

fn lent_by(game: GameId, used: &Path, others: Vec<PathBuf>, number: u32) -> Vec<(PathBuf, Lent)> {
    if others.is_empty() {
        return Vec::new();
    }
    let music = best_music(game, used, &others);
    let (mut films, mut texts) = (None, None);
    if game == GameId::S4 {
        let all: Vec<PathBuf> = [used.to_path_buf()].into_iter().chain(others.iter().cloned()).collect();
        films = films_first(all, number).into_iter().next();
        texts = texts_from(used, &others, number);
    }
    let maps = maps_of(game, used, &others);
    let of = |copy: PathBuf| {
        let is = |c: &Option<PathBuf>| c.as_ref() == Some(&copy);
        let lent = Lent { music: is(&music), films: is(&films), texts: is(&texts), maps: maps.iter().filter(|m| m.copy == copy).count() };
        (copy, lent)
    };
    others.into_iter().map(of).collect()
}

/// Files for a copy that is to have everything: from which folder, which files of it, and where
/// they go in the copy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Files {
    pub from: PathBuf,
    pub names: Vec<PathBuf>,
    pub to: PathBuf,
}

/// What a copy of the one in use would lack.
pub fn files(game: GameId) -> Vec<Files> {
    folder(game).map_or_else(Vec::new, |used| files_for(game, &used))
}

/// What this copy lacks and any other one has.
pub fn files_for(game: GameId, copy: &Path) -> Vec<Files> {
    let mut others = folder(game).into_iter().chain(real_others(game)).collect::<Vec<_>>();
    others.retain(|o| o != copy && !matches!(game, GameId::S1 | GameId::Wl));
    if others.is_empty() {
        return Vec::new();
    }
    if game == GameId::S4 {
        // (what lies in an archive is there, too)
        install::prepare_archives(copy);
    }
    files_of(game, copy, &others)
}

/// What it is, for people.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    Maps,
    Films,
    Sounds,
    Pictures,
    Texts,
}

impl Files {
    pub fn kind(&self) -> Kind {
        let first = self.to.iter().next().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
        match first.as_str() {
            "" | "snd" | "theme" => Kind::Sounds,
            "gfx" => Kind::Pictures,
            "video" | "videoen" | "videofr" => Kind::Films,
            _ if self.to.starts_with(MORE) => Kind::Texts,
            _ => Kind::Maps,
        }
    }
}

fn files_of(game: GameId, used: &Path, others: &[PathBuf]) -> Vec<Files> {
    let mut out = Vec::new();
    if let Some(copy) = best_music(game, used, others) {
        out.push(Files { names: music_files(game, &copy), from: copy, to: PathBuf::new() });
    }
    if game == GameId::S4 {
        // (whole folders: the copy may be played in another language one day)
        for name in ["Video", "VideoEN", "VideoFR"].iter().filter(|n| at(used, n).is_none()) {
            if let Some(from) = others.iter().find_map(|o| at(o, name)) {
                out.push(Files { names: names_in(&from), from, to: name.into() });
            }
        }
        others.iter().for_each(|o| parts_of_4(used, o, &mut out));
    }
    for m in maps_of(game, used, others) {
        let Some((from, name)) = m.path.parent().zip(m.path.file_name()) else { continue };
        // (written as it is there: `WORLDS` and `Worlds` would be two folders)
        let to = at(used, m.folder).and_then(|p| p.strip_prefix(used).ok().map(Path::to_path_buf)).unwrap_or_else(|| m.folder.into());
        match out.iter_mut().find(|f| f.from == from) {
            Some(f) => f.names.push(name.into()),
            None => out.push(Files { from: from.into(), names: vec![name.into()], to }),
        }
    }
    out.retain(|f| !f.names.is_empty());
    out
}

/// Missions, music, voices and pictures of Settlers IV that only another edition has: whole files
/// with a name that this one does not know. Never what the rules go by (`GameData`, `Config`).
fn parts_of_4(used: &Path, other: &Path, out: &mut Vec<Files>) {
    const PLACES: [&str; 5] = ["Map/Campaign", "Snd", "Snd/Campaign", "Snd/CampaignEN", "Gfx"];
    let mut add = |from: PathBuf, to: PathBuf, mut names: Vec<PathBuf>| {
        names.retain(|n| from.join(n).is_file() && !out.iter().any(|f| f.to == to && f.names.contains(n)));
        if !names.is_empty() {
            out.push(Files { from, names, to });
        }
    };
    for place in PLACES {
        let Some(from) = at(other, place) else { continue };
        let own = at(used, place).unwrap_or_else(|| used.join(place));
        let there = |n: &Path| entry(&own, |o| n.to_str().is_some_and(|n| o.eq_ignore_ascii_case(n))).is_some() || install::resolve(&own.join(n)).is_file();
        let names = names_in(&from).into_iter().filter(|n| !there(n)).collect();
        add(from, own.strip_prefix(used).unwrap_or(Path::new(place)).to_path_buf(), names);
    }
    // (texts are numbered as in the program of their own edition, so that comes along)
    let known = |n: &Path| n.to_str().and_then(|n| n.to_lowercase().strip_prefix("s4_texts.dat")?.parse().ok()).is_some_and(|number| text_file(used, number).is_none() && text_file(&used.join(MORE), number).is_none());
    let texts: Vec<PathBuf> = at(other, "Txt").map(|f| names_in(&f)).unwrap_or_default().into_iter().filter(|n| known(n)).collect();
    let program = install::exe_path(other).and_then(|p| Some((p.parent()?.to_path_buf(), PathBuf::from(p.file_name()?))));
    if let (false, Some(from), Some((home, program))) = (texts.is_empty(), at(other, "Txt"), program) {
        add(from, Path::new(MORE).join("Txt"), texts);
        if install::exe_path(&used.join(MORE)).is_none() {
            add(home, MORE.into(), vec![program]);
        }
    }
}

fn names_in(folder: &Path) -> Vec<PathBuf> {
    let mut names: Vec<PathBuf> = std::fs::read_dir(folder).into_iter().flatten().flatten().map(|e| e.file_name().into()).collect();
    names.sort();
    names
}

#[cfg(test)]
mod tests {
    use super::*;

    fn made(name: &str, files: &[(&str, &[u8])]) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("wusel-lends-{name}-{}", std::process::id()));
        _ = std::fs::remove_dir_all(&dir);
        for (f, what) in files {
            let p = dir.join(f);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, what).unwrap();
        }
        dir
    }

    fn shown(from: &Path, all: &[Files]) -> Vec<String> {
        let slashes = |p: &Path| p.display().to_string().replace('\\', "/");
        all.iter().flat_map(|f| f.names.iter().map(move |n| format!("{} > {}", slashes(f.from.join(n).strip_prefix(from).unwrap()), slashes(&f.to.join(n))))).collect()
    }

    /// The same map in another language is no other map, and the CD goes before MIDI.
    #[test]
    fn two_editions_of_settlers_2() {
        let dir = made("2", &[
            ("he/DATA/MAPS3/akarte01.wld", b"WORLD_V1.0Kampf......the same land of both"),
            ("he/DATA/MAPS4/karte01.wld", b"another one, not so long"),
            ("he/WORLDS/mine.swd", b"mine"),
            ("he/DATA/music/01.mid", b"x"),
            ("gog/DATA/MAPS3/omap01.wld", b"WORLD_V1.0Battle.....the same land of both"),
            ("gog/DATA/MAPS4/MAP01.WLD", b"another one, not SO LONG"),
            ("gog/Worlds/MINE.SWD", b"with the same name"),
            ("gog/Worlds/theirs.swd", b"theirs"),
            ("gog/Worlds/readme.txt", b"no map"),
            ("gog/SETTLERS2.ins", b"x"),
            ("gog/SETTLERS2.gog", b"x"),
        ]);
        let (he, gog) = (dir.join("he"), dir.join("gog"));
        let of = |used: &Path, other: &Path| lent_by(GameId::S2, used, vec![other.into()], 1).remove(0).1;
        assert_eq!(of(&he, &gog), Lent { music: true, maps: 2, ..Lent::default() });
        assert_eq!(of(&gog, &he), Lent { maps: 1, ..Lent::default() });
        let files = shown(&gog, &files_of(GameId::S2, &he, &[gog.clone()]));
        let all = ["SETTLERS2.gog > SETTLERS2.gog", "SETTLERS2.ins > SETTLERS2.ins", "DATA/MAPS4/MAP01.WLD > DATA/MAPS4/MAP01.WLD", "Worlds/theirs.swd > WORLDS/theirs.swd"];
        assert!(files.len() == 4 && all.iter().all(|f| files.contains(&f.to_string())), "{files:?}");
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// Films in the player's language wherever they are; a mission from the copy that has it.
    #[test]
    fn two_editions_of_settlers_4() {
        let dir = made("4", &[
            ("gold/Video/S4.bik", b"x"),
            ("gold/Map/User/a.map", b"a"),
            ("he/Video/S4.bik", b"x"),
            ("he/VideoEN/Vorintro_US.bik", b"x"),
            ("he/VideoFR/S4.bik", b"x"),
            ("he/Map/User/b.map", b"b of the other one"),
            ("he/Txt/s4_texts.dat1", b"x"),
            ("he/Txt/s4_texts.dat2", b"x"),
            ("he/S4_Main.exe", b"x"),
            ("gold/Txt/S4_TEXTS.DAT1", b"x"),
            ("gold/Map/Campaign/Roman01.map", b"x"),
            ("he/Map/Campaign/roman01.map", b"x"),
            ("he/Map/Campaign/MCD2_roman1.map", b"x"),
            ("gold/Snd/0.snd", b"x"),
            ("he/Snd/0.snd", b"longer"),
            ("he/Snd/Trojans_settle_03.mp3", b"x"),
            ("he/Snd/CampaignEN/dark01.mp3", b"x"),
            ("gold/Gfx/1.gfx", b"x"),
            ("he/Gfx/40.gfx", b"x"),
            ("he/GameData/SettlerValuesMP.xml", b"x"),
        ]);
        let (gold, he) = (dir.join("gold"), dir.join("he"));
        let of = |used: &Path, other: &Path, number| lent_by(GameId::S4, used, vec![other.into()], number).remove(0).1;
        assert_eq!(of(&gold, &he, 2), Lent { films: true, texts: true, maps: 1, music: false });
        assert_eq!(of(&gold, &he, 1).texts, false);
        assert_eq!(of(&he, &gold, 2), Lent { maps: 1, ..Lent::default() });
        // nobody has it in Polish: English films, no texts
        assert_eq!(of(&gold, &he, 5), Lent { films: true, maps: 1, ..Lent::default() });
        let lacks = files_of(GameId::S4, &gold, &[he.clone()]);
        let mut names = shown(&he, &lacks);
        names.sort();
        assert_eq!(names, [
            "Gfx/40.gfx > Gfx/40.gfx",
            "Map/Campaign/MCD2_roman1.map > Map/Campaign/MCD2_roman1.map",
            "Map/User/b.map > Map/User/b.map",
            "S4_Main.exe > From another edition/S4_Main.exe",
            "Snd/CampaignEN/dark01.mp3 > Snd/CampaignEN/dark01.mp3",
            "Snd/Trojans_settle_03.mp3 > Snd/Trojans_settle_03.mp3",
            "Txt/s4_texts.dat2 > From another edition/Txt/s4_texts.dat2",
            "VideoEN/Vorintro_US.bik > VideoEN/Vorintro_US.bik",
            "VideoFR/S4.bik > VideoFR/S4.bik",
        ]);
        let mut kinds: Vec<Kind> = lacks.iter().map(Files::kind).collect();
        kinds.sort();
        kinds.dedup();
        assert_eq!(kinds, [Kind::Maps, Kind::Films, Kind::Sounds, Kind::Pictures, Kind::Texts]);
        // once it has them it lacks nothing, and its texts are read from there
        for f in &lacks {
            for n in &f.names {
                std::fs::create_dir_all(gold.join(&f.to)).unwrap();
                std::fs::copy(f.from.join(n), gold.join(&f.to).join(n)).unwrap();
            }
        }
        assert_eq!(files_of(GameId::S4, &gold, &[he.clone()]), []);
        assert_eq!(texts_from(&gold, &[gold.join(MORE)], 2), Some(gold.join(MORE)));
        std::fs::remove_dir_all(dir).unwrap();
    }
}

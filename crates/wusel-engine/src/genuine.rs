// SPDX-License-Identifier: GPL-3.0-or-later

//! Whether the files of a game are those of an edition we know. Whoever has changed them gets another game than
//! everybody else, and faults that nobody else can find: they are told once, and may go on all the same.
//!
//! `genuine.txt` has sums (SHA-256) of the files the rules read ([`wusel_game::rules::Rules::load`]) in the History Edition, the
//! Gold Edition of GOG and three editions on disc. They hardly differ, so there is one list for all: a file is right if any
//! of them has it like that. What the languages, patches of the pictures or other scripts of missions change is not in it, nor
//! the program of the game: names and pointers are read from it, and no rules, so it only has to be there. Maps are known by
//! their names; for IV four that the History Edition has only from its makers' own tests are left out, as nobody would miss them.

//!
//! `genuine-1-3.txt` has the same of the other three, from their History Editions and Settlers III of GOG: what the missions
//! are read from, with sums, and the names of the other maps. Not `DATA.DAT` of III: it is in the language of the shop. Of I and II nobody has given us the sums of another edition, so
//! nothing is said about one.
//!
//! Our own copies of the games go by both lists, too: a file that somebody had changed before it was copied is exchanged as
//! soon as the game has the right one (`home/own.rs`).

use crate::paths;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;
use wusel_formats::install;
use wusel_match::copies::{self, Edition};
use wusel_match::GameId;
use wusel_menu::world::tag;

const KNOWN: &str = include_str!("genuine.txt");
/// The same with the game in front of each line.
const OTHERS: &str = include_str!("genuine-1-3.txt");
/// Counted up when a list or what is made of it changes.
const FORM: u32 = 3;

/// What is not as in any edition we know.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Odd {
    /// Files of the rules, each with its sum here.
    pub changed: Vec<(String, String)>,
    /// Files of the rules that are missing, or the program of the game.
    pub missing: Vec<String>,
    pub maps: Vec<String>,
}

impl Odd {
    pub fn is_none(&self) -> bool {
        *self == Odd::default()
    }

    /// For the makers of the program: names of files, and sums. Not where they lie.
    pub fn words(&self) -> String {
        let changed = self.changed.iter().map(|(file, sum)| format!("changed: {file} {sum}"));
        let missing = self.missing.iter().map(|f| format!("missing: {f}"));
        let maps = (!self.maps.is_empty()).then(|| format!("no such map: {}", self.maps.join(", ")));
        changed.chain(missing).chain(maps).collect::<Vec<_>>().join("\n")
    }

    /// What does not work without the missing files, each once: the ends of the names of its texts (`page-odd-no-`…).
    /// Where no match begins, nothing else matters.
    pub fn lacks(&self, game: GameId) -> Vec<&'static str> {
        let mut all: Vec<_> = self.missing.iter().filter_map(|f| lack(game, f)).collect();
        all.sort_unstable();
        all.dedup();
        if all.contains(&"match") { vec!["match"] } else { all }
    }

    /// The same as before?
    pub fn sum(&self) -> String {
        hex::encode(&Sha256::digest(serde_json::to_vec(self).unwrap_or_default())[..8])
    }
}

/// What does not work without this file of the rules, or the program. `None`: there is nothing to say about it.
fn lack(game: GameId, file: &str) -> Option<&'static str> {
    let name = file.rsplit('/').next().unwrap_or(file);
    let knows = sums_of(game, file).is_some();
    Some(match name {
        _ if matches!(game, GameId::S2 | GameId::S3) => return (knows && file.contains('/')).then_some("missions"),
        "buildingInfo.xml" | "jobInfo.xml" | "objectInfo.xml" | "SettlerValues.xml" if game == GameId::S4 => "match",
        "BuildingTrigger.xml" => "smoke",
        // (words are found by their names, and those are in it)
        "S4_Main.exe" => "words",
        // (sounds, pictures of the land and the like: of those only a copy of ours tells)
        _ if !knows => return None,
        _ if file.starts_with("Gfx/") => "settlers",
        // (Wusel has numbers of its own for what stands in these)
        _ if game == GameId::S4 => "numbers",
        _ => return None,
    })
}

/// Of the list of this game: what it is, the sum if it has one, and the file.
fn known(game: GameId) -> impl Iterator<Item = (&'static str, &'static str, &'static str)> {
    let list = if game == GameId::S4 { KNOWN } else { OTHERS };
    let before = if game == GameId::S4 { "" } else { tag(game) };
    list.lines().filter_map(move |l| {
        let (kind, rest) = l.strip_prefix(before)?.trim_start().split_once(' ')?;
        if kind.starts_with("map") { Some((kind, "", rest)) } else { rest.split_once(' ').map(|(sum, file)| (kind, sum, file)) }
    })
}

/// The sums that this file has in the editions we know; `None`: nothing is known of it, or of this edition. `path`: in the
/// folder of the game.
pub fn sums(game: GameId, edition: Edition, path: &str) -> Option<Vec<&'static str>> {
    if !knows(game, edition) {
        return None;
    }
    sums_of(game, path)
}

fn sums_of(game: GameId, path: &str) -> Option<Vec<&'static str>> {
    let all: Vec<_> = known(game).filter(|k| k.0.starts_with("rule") && k.2.eq_ignore_ascii_case(path)).map(|k| k.1).collect();
    (!all.is_empty()).then_some(all)
}

/// The files that this edition has, as far as we know them.
pub fn files(game: GameId, edition: Edition) -> Vec<PathBuf> {
    let history = edition == Edition::History;
    let mut all: Vec<PathBuf> = known(game).filter(|k| knows(game, edition) && (history || !k.0.ends_with("-he"))).map(|k| k.2.into()).collect();
    all.dedup();
    all
}

fn knows(game: GameId, edition: Edition) -> bool {
    match game {
        GameId::S1 | GameId::S2 => edition == Edition::History,
        GameId::S3 => matches!(edition, Edition::History | Edition::Gog),
        GameId::S4 => true,
        GameId::Wl => false,
    }
}

/// Where a file lies, also in an archive of the Gold Edition.
fn place(game: GameId, root: &Path, file: &str) -> Option<PathBuf> {
    if game == GameId::S4 { Some(install::resolve(&root.join(file))) } else { copies::at(root, file) }.filter(|p| p.is_file())
}

fn look(game: GameId, root: &Path, history: bool) -> Odd {
    let mut odd = Odd::default();
    let mut files: Vec<&str> = known(game).filter(|k| k.0 == "rule" || history && k.0 == "rule-he").map(|k| k.2).collect();
    files.dedup();
    for file in files {
        match place(game, root, file).map(std::fs::read) {
            Some(Ok(data)) => {
                let sum = hex::encode(Sha256::digest(&data));
                if !sums_of(game, file).is_some_and(|all| all.contains(&&*sum)) {
                    odd.changed.push((file.into(), sum));
                }
            }
            // (somebody else has it open: no reason to say anything)
            Some(Err(e)) => log::debug!("{file}: {e}"),
            // (only the History Edition has this one)
            None if file.ends_with("SettlerValuesMp.xml") && !history => {}
            None => odd.missing.push(file.into()),
        }
    }
    if game == GameId::S4 && install::exe_path(root).is_none() {
        odd.missing.push("S4_Main.exe".into());
    }
    let maps = known(game).filter(|k| k.0 == "map" || history && k.0 == "map-he").map(|k| k.2);
    odd.maps = maps.filter(|m| place(game, root, m).is_none()).map(String::from).collect();
    if game == GameId::S3 && !history {
        named_otherwise(root, &mut odd.maps);
    }
    odd
}

/// The names on the list are those of the History Edition; the shops sold III in other languages, too, with other names of
/// the same maps. There a folder that has at least as many maps not on the list as it lacks is whole. One or two missing
/// maps are no other language, whatever maps of their own the players have put there.
fn named_otherwise(root: &Path, missing: &mut Vec<String>) {
    let all: Vec<String> = known(GameId::S3).filter(|k| k.0 == "map").map(|k| k.2.to_string()).collect();
    let of = |files: &[String], folder: &str| files.iter().filter(|m| folder_of(m) == folder).count();
    let mut whole: Vec<String> = missing.iter().map(|m| folder_of(m).to_string()).collect();
    whole.dedup();
    whole.retain(|f| others(root, f).len() >= of(missing, f));
    if !whole.iter().any(|f| of(missing, f) * 4 >= of(&all, f)) {
        return;
    }
    for f in whole {
        log::info!("{}: {} maps in {f} are not there by the names we know, and as many others are", GameId::S3.title(), of(missing, &f));
        missing.retain(|m| folder_of(m) != f);
    }
}

fn folder_of(file: &str) -> &str {
    file.rsplit_once('/').map_or("", |f| f.0)
}

/// The maps of III in this folder that are not on the list, in order.
fn others(root: &Path, folder: &str) -> Vec<String> {
    let all = copies::at(root, folder).and_then(|d| std::fs::read_dir(d).ok()).into_iter().flatten().flatten();
    let names = all.map(|e| format!("{folder}/{}", e.file_name().to_string_lossy()));
    let mut names: Vec<String> = names.filter(|n| n.to_lowercase().ends_with(".map") && !known(GameId::S3).any(|k| k.2.eq_ignore_ascii_case(n))).collect();
    names.sort();
    names
}

/// What was found the last time, as long as nobody has touched a file since.
#[derive(Serialize, Deserialize)]
struct Kept {
    state: String,
    odd: Odd,
}

/// The files as the system knows them: nothing is read for it.
fn state(game: GameId, root: &Path, history: bool) -> String {
    let mut sum = Sha256::new();
    sum.update(format!("{FORM}|{history}|{}", root.display()));
    let program = if game == GameId::S4 { install::exe_path(root) } else { None };
    for file in known(game).map(|k| place(game, root, k.2)).chain([program]) {
        let about = file.and_then(|f| std::fs::metadata(f).ok()).map(|m| (m.len(), m.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_nanos())));
        sum.update(format!("|{about:?}"));
    }
    // (those count, too: `named_otherwise`)
    if game == GameId::S3 && !history {
        let mut folders: Vec<&str> = known(game).filter(|k| k.0 == "map").map(|k| folder_of(k.2)).collect();
        folders.dedup();
        folders.iter().for_each(|f| sum.update(format!("|{:?}", others(root, f))));
    }
    hex::encode(sum.finalize())
}

/// Looks at the folder that a game is read from. Not for the thread that draws: it reads 3 MB the first time.
/// `None`: the game is not there, or nothing is known of its edition.
pub fn look_at(game: GameId, root: &Path) -> Option<Odd> {
    let name = if game == GameId::S4 { "genuine.json".into() } else { format!("genuine-{}.json", tag(game)) };
    look_with(game, root, &paths::user_dir().join("cache").join(name))
}

fn look_with(game: GameId, root: &Path, kept: &Path) -> Option<Odd> {
    if !game.is_in(root) {
        return None;
    }
    let edition = copies::look(game, root.into()).edition;
    if !knows(game, edition) {
        log::info!("{}: no sums of this edition", game.title());
        return None;
    }
    let begin = std::time::Instant::now();
    if game == GameId::S4 {
        install::prepare_archives(root);
    }
    let history = edition == Edition::History;
    let state = state(game, root, history);
    let before = std::fs::read(kept).ok().and_then(|d| serde_json::from_slice::<Kept>(&d).ok()).filter(|k| k.state == state);
    let again = before.is_some();
    let odd = before.map_or_else(|| look(game, root, history), |k| k.odd);
    if !again
        && let Ok(text) = serde_json::to_vec(&Kept { state, odd: odd.clone() })
        && let Err(e) = kept.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|()| wusel_files::replace(kept, &text))
    {
        log::debug!("{}: {e}", kept.display());
    }
    log::info!("the files of {}: {} changed, {} missing, {} maps missing, after {:.0?}", game.title(), odd.changed.len(), odd.missing.len(), odd.maps.len(), begin.elapsed());
    // (a report has these lines)
    odd.words().lines().for_each(|l| log::warn!("{}, {l}", game.title()));
    Some(odd)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_list_can_be_read() {
        let kinds = |game, all: [&str; 4]| all.map(|kind| known(game).filter(|k| k.0 == kind).count());
        let all = ["rule", "rule-he", "map", "map-he"];
        assert_eq!(kinds(GameId::S4, all), [27, 0, 170, 42]);
        assert_eq!([GameId::S1, GameId::S2, GameId::S3].map(|g| kinds(g, all)), [[9, 0, 0, 0], [49, 0, 30, 0], [72, 0, 89, 0]]);
        assert_eq!(known(GameId::S4).count(), KNOWN.lines().count());
        for game in [GameId::S1, GameId::S2, GameId::S3, GameId::S4] {
            assert!(known(game).filter(|k| !k.0.starts_with("map")).all(|k| k.1.len() == 64 && k.1.bytes().all(|b| b.is_ascii_hexdigit())));
            // (what is not copied could not be looked at in a copy)
            assert!(known(game).all(|k| copies::is_needed(game, k.2)));
        }
        assert!(sums(GameId::S3, Edition::Gog, "DATA.DAT").is_none(), "in the language of the shop");
        assert!(sums(GameId::S2, Edition::History, "data/maps/MISS203.WLD").is_some() && sums(GameId::S2, Edition::Gog, "DATA/MAPS/MISS203.WLD").is_none());
        assert!(sums(GameId::S4, Edition::Gold, "Gfx/2.gfx").is_none() && files(GameId::S2, Edition::Gog).is_empty());
        assert_eq!(files(GameId::S3, Edition::History).len(), files(GameId::S3, Edition::Gog).len());
    }

    /// The other games as they are here, whichever edition.
    #[test]
    fn the_games_here_are_as_they_should_be() {
        let kept = std::env::temp_dir().join(format!("wusel-genuine-others-{}", std::process::id()));
        for game in [GameId::S1, GameId::S2, GameId::S3] {
            let Some(root) = wusel_match::files::folder(game) else { continue };
            assert!(look_with(game, &root, &kept.join(tag(game))).is_none_or(|o| o.is_none()), "nothing to say about {}", root.display());
        }
        _ = std::fs::remove_dir_all(&kept);
    }

    /// III as it was sold in another language: nobody is told that maps are missing which only have another name.
    #[test]
    fn maps_with_other_names() {
        let d = std::env::temp_dir().join(format!("wusel-genuine-names-{}", std::process::id()));
        _ = std::fs::remove_dir_all(&d);
        let (single, multi) = (d.join("map/Single"), d.join("map/Multi"));
        std::fs::create_dir_all(&single).unwrap();
        std::fs::create_dir_all(&multi).unwrap();
        let all: Vec<&str> = known(GameId::S3).filter(|k| k.0 == "map").map(|k| k.2).collect();
        let singles = all.iter().filter(|m| m.starts_with("Map/SINGLE/")).count();
        for n in 0..singles {
            std::fs::write(single.join(format!("Anfänger {n}.MAP")), "x").unwrap();
        }
        // one is not enough for a whole folder, and a text is no map
        std::fs::write(multi.join("Insel.map"), "x").unwrap();
        std::fs::write(multi.join("Liste.txt"), "x").unwrap();
        let maps = |history| look(GameId::S3, &d, history).maps;
        assert_eq!(maps(false).len(), all.len() - singles);
        assert!(maps(false).iter().all(|m| m.starts_with("Map/MULTI/")));
        assert_eq!(maps(true).len(), all.len(), "there the names are known");
        let before = state(GameId::S3, &d, false);
        std::fs::remove_file(single.join("Anfänger 0.MAP")).unwrap();
        assert_eq!(maps(false).len(), all.len(), "one is missing: all are named");
        assert!(state(GameId::S3, &d, false) != before, "looked at again");
        // the names we know, one missing, and maps of the player
        all.iter().skip(1).for_each(|m| std::fs::write(d.join(m.replace("SINGLE", "Single").replace("MULTI", "Multi").replace("Map/", "map/")), "x").unwrap());
        assert_eq!(maps(false), [all[0]], "a map of one's own is not the missing one");
        std::fs::remove_dir_all(&d).unwrap();
    }

    /// Without it people would read that something is missing which works, or the other way round.
    #[test]
    fn what_is_lost_with_a_file() {
        let of = |game, files: &[&str]| Odd { missing: files.iter().map(|f| f.to_string()).collect(), ..Odd::default() }.lacks(game);
        assert_eq!(of(GameId::S4, &["GameData/BuildingTrigger.xml"]), ["smoke"]);
        assert_eq!(of(GameId::S4, &["Gfx/20.jil", "Gfx/21.gil", "S4_Main.exe", "Config/Magic.cfg"]), ["numbers", "settlers", "words"]);
        assert_eq!(of(GameId::S4, &["GameData/BuildingTrigger.xml", "GameData/objectInfo.xml"]), ["match"]);
        assert_eq!(of(GameId::S3, &["S3/MIS_M/R/R1.MAP", "SND/x"]), ["missions"]);
        assert!(of(GameId::S4, &["Snd/3.snd"]).is_empty() && of(GameId::S4, &[]).is_empty());
    }

    /// A copy of what is looked at, with the player's own files, changed step by step.
    #[test]
    fn a_whole_edition_and_a_changed_one() {
        let Some(root) = wusel_match::files::folder(GameId::S4) else { return };
        let d = std::env::temp_dir().join(format!("wusel-genuine-{}", std::process::id()));
        _ = std::fs::remove_dir_all(&d);
        let kept = d.join("kept.json");
        std::fs::create_dir_all(&d).unwrap();
        assert_eq!(look_with(GameId::S4, &root, &kept), Some(Odd::default()), "nothing to say about {}", root.display());
        install::prepare_archives(&root);
        let history = copies::look(GameId::S4, root.clone()).edition == Edition::History;
        let copy = d.join("game");
        for (kind, _, file) in known(GameId::S4) {
            let Some(from) = place(GameId::S4, &root, file) else { continue };
            let to = copy.join(file);
            std::fs::create_dir_all(to.parent().unwrap()).unwrap();
            // (of a map only the name counts)
            if kind == "rule" { _ = std::fs::write(&to, std::fs::read(from).unwrap()) } else { std::fs::write(&to, "x").unwrap() }
        }
        std::fs::write(copy.join("S4_Main.exe"), "any").unwrap();
        assert_eq!(look(GameId::S4, &copy, history), Odd::default());
        std::fs::write(copy.join("Config/Magic.cfg"), "other").unwrap();
        std::fs::remove_file(copy.join("GameData/jobInfo.xml")).unwrap();
        let map = known(GameId::S4).find(|k| k.0 == "map").unwrap().2;
        std::fs::remove_file(copy.join(map)).unwrap();
        let odd = look_with(GameId::S4, &copy, &kept).unwrap();
        assert_eq!((odd.changed[0].0.as_str(), odd.changed.len(), odd.missing.clone(), odd.maps.clone()), ("Config/Magic.cfg", 1, vec!["GameData/jobInfo.xml".into()], vec![map.to_string()]));
        assert_eq!(odd.lacks(GameId::S4), ["match"]);
        let words = odd.words();
        assert!(words.contains("missing: GameData/jobInfo.xml") && words.contains(map) && !words.contains(&*d.display().to_string()), "{words}");
        // known from now on, until somebody touches a file
        assert_eq!(look_with(GameId::S4, &copy, &kept).unwrap(), odd);
        std::fs::write(copy.join("Config/Magic.cfg"), "another one").unwrap();
        std::fs::write(copy.join(map), "x").unwrap();
        let now = look_with(GameId::S4, &copy, &kept).unwrap();
        assert!(now.maps.is_empty() && now.sum() != odd.sum());
        _ = std::fs::remove_dir_all(&d);
    }
}

//! Where the files of every game are: `WUSEL_DATA` (Settlers IV) and
//! `WUSEL_DATA_S1` … `_S3`, `_WL`, a folder the player chose, else the places where
//! Ubisoft Connect and GOG install, on Windows or inside Wine and Proton.
//! Of a game that is there several times (say, as History Edition and from
//! GOG) the first copy is used, or the one that was [`choose`]n.
//! The Settlers II 10th Anniversary is found the same way (`WUSEL_DATA_S2NG`), but nobody plays it here:
//! only its models are used ([`tenth`]).

use crate::GameId;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use wusel_formats::install;
use wusel_formats_wl::{model::Data as WlData, po::Texts};

impl GameId {
    /// The environment variable that names its folder.
    pub fn variable(self) -> &'static str {
        match self {
            GameId::S4 => "WUSEL_DATA",
            GameId::S1 => "WUSEL_DATA_S1",
            GameId::S2 => "WUSEL_DATA_S2",
            GameId::S3 => "WUSEL_DATA_S3",
            GameId::Wl => "WUSEL_DATA_WL",
        }
    }

    /// The History Edition's number in Ubisoft Connect.
    fn ubisoft_id(self) -> Option<u32> {
        Some(match self {
            GameId::S1 => 11662,
            GameId::S2 => 11783,
            GameId::S3 => 11784,
            GameId::S4 => 11785,
            GameId::Wl => return None,
        })
    }

    /// Does `folder` hold this game? (Upper and lower case differ between
    /// the editions.)
    pub fn is_in(self, folder: &Path) -> bool {
        let has = |path: &[&str]| has(folder, path);
        match self {
            GameId::S1 => ["SPAD.PA", "SPAE.PA", "SPAF.PA"].iter().any(|a| has(&["loca", a]) || has(&[a])),
            GameId::S2 => has(&["DATA", "MAP_0_Z.LST"]) && has(&["GFX", "PALETTE"]),
            GameId::S3 => {
                has(&["Map"])
                    && entry(folder, |n| n.eq_ignore_ascii_case("GFX"))
                        .and_then(|gfx| entry(&gfx, |n| n.to_ascii_lowercase().starts_with("siedler3_")))
                        .is_some()
            }
            GameId::Wl => ["tribes/initialization", "world", "scripting"].iter().all(|f| folder.join(f).is_dir()),
            // on Windows, Settlers III's folders have the same names, and some of the 10th Anniversary's
            GameId::S4 => {
                folder.join("Gfx").is_dir() && folder.join("Map").is_dir() && !GameId::S3.is_in(folder) && !has(&["settings", "buildings.xml"])
            }
        }
    }
}

/// This lies in `folder`, whatever the case of the names.
fn has(folder: &Path, path: &[&str]) -> bool {
    let mut at = folder.to_path_buf();
    path.iter().all(|name| match entry(&at, |n| n.eq_ignore_ascii_case(name)) {
        Some(p) => {
            at = p;
            true
        }
        None => false,
    })
}

/// Names a folder of The Settlers II 10th Anniversary.
const TENTH: &str = "WUSEL_DATA_S2NG";

/// Does `folder` hold The Settlers II 10th Anniversary?
pub fn is_tenth(folder: &Path) -> bool {
    [&["settings", "buildings.xml"][..], &["character"], &["buildings"]].iter().all(|path| has(folder, &[&["data"], *path].concat()))
}

/// First entry of a folder whose name `wanted` accepts.
pub(crate) fn entry(folder: &Path, wanted: impl Fn(&str) -> bool) -> Option<PathBuf> {
    let mut found: Vec<PathBuf> = std::fs::read_dir(folder)
        .ok()?
        .flatten()
        .filter(|e| e.file_name().to_str().is_some_and(&wanted))
        .map(|e| e.path())
        .collect();
    found.sort();
    found.into_iter().next()
}

#[derive(Default)]
struct Search {
    /// Folders the player chose, or the platform knows about.
    given: Vec<PathBuf>,
    /// What the search found; `None` before it ran.
    found: Option<Found>,
    chosen: BTreeMap<GameId, PathBuf>,
}

#[derive(Default)]
struct Found {
    games: BTreeMap<GameId, Vec<PathBuf>>,
    /// Copies of The Settlers II 10th Anniversary.
    tenth: Vec<PathBuf>,
}

impl Search {
    /// Everything that is there. The first time this searches.
    fn found(&mut self) -> &Found {
        self.found.get_or_insert_with(|| search(&self.given))
    }
}

static SEARCH: Mutex<Search> = Mutex::new(Search { given: Vec::new(), found: None, chosen: BTreeMap::new() });

/// Look in these folders (and the folders in them) first.
pub fn add_folders(folders: impl IntoIterator<Item = PathBuf>) {
    let mut s = SEARCH.lock().unwrap();
    for folder in folders {
        if !s.given.contains(&folder) {
            s.given.push(folder);
            s.found = None;
        }
    }
}

/// The folder of `game`, if it is installed. The first call searches, which
/// can take a moment on a slow disk.
pub fn folder(game: GameId) -> Option<PathBuf> {
    folders(game).into_iter().next()
}

/// All copies of `game`, the one in use first.
pub fn folders(game: GameId) -> Vec<PathBuf> {
    let mut s = SEARCH.lock().unwrap();
    let mut list = s.found().games.get(&game).cloned().unwrap_or_default();
    if let Some(p) = s.chosen.get(&game).filter(|p| list.contains(p) || game.is_in(p)) {
        list.retain(|q| q != p);
        list.insert(0, p.clone());
    }
    list
}

/// The folder of The Settlers II 10th Anniversary, if it is installed.
pub fn tenth() -> Option<PathBuf> {
    SEARCH.lock().unwrap().found().tenth.first().cloned()
}

/// Use this copy of `game` from now on, if the game is really in it.
pub fn choose(game: GameId, folder: PathBuf) {
    if game == GameId::S4 {
        // much of its code asks there
        install::choose(Some(folder.clone()));
    }
    SEARCH.lock().unwrap().chosen.insert(game, folder);
}

/// Folders the player has told of are not looked at any more. (Those that the
/// search finds by itself stay.)
pub fn drop_folders(folders: &[PathBuf]) {
    let mut s = SEARCH.lock().unwrap();
    s.given.retain(|f| !folders.contains(f));
    s.found = None;
}

/// Use the first copy found again.
pub fn unchoose(game: GameId) {
    if game == GameId::S4 {
        install::choose(None);
    }
    SEARCH.lock().unwrap().chosen.remove(&game);
}

/// All games found.
pub fn installed() -> Vec<GameId> {
    GameId::ALL.into_iter().filter(|&g| folder(g).is_some()).collect()
}

/// Searches again, in `folders` too. What was found before is there until this has an answer,
/// so that a thread of its own can do it.
pub fn look_again(folders: impl IntoIterator<Item = PathBuf>) {
    let mut given = SEARCH.lock().unwrap().given.clone();
    given.extend(folders);
    let found = search(&given);
    let mut s = SEARCH.lock().unwrap();
    // (somebody may have told of another folder meanwhile: then it is not all yet)
    let all = s.given.iter().all(|g| given.contains(g));
    for g in given {
        if !s.given.contains(&g) {
            s.given.push(g);
        }
    }
    s.found = all.then_some(found);
}

/// Search again (after an installation).
pub fn forget() {
    SEARCH.lock().unwrap().found = None;
}

fn add(found: &mut Found, game: GameId, folder: PathBuf) {
    add_to(found.games.entry(game).or_default(), folder);
}

fn add_to(list: &mut Vec<PathBuf>, folder: PathBuf) {
    // (one folder can be found on two ways)
    let real = |f: &PathBuf| f.canonicalize().unwrap_or_else(|_| f.clone());
    if !list.contains(&folder) && !list.iter().any(|f| real(f) == real(&folder)) {
        list.push(folder);
    }
}

fn search(given: &[PathBuf]) -> Found {
    let mut found = Found::default();
    for p in std::env::var_os(TENTH).iter().flat_map(std::env::split_paths).filter(|p| is_tenth(p)) {
        add_to(&mut found.tenth, p);
    }
    for game in GameId::ALL {
        let Some(list) = std::env::var_os(game.variable()).filter(|v| !v.is_empty()) else { continue };
        for p in std::env::split_paths(&list) {
            if game.is_in(&p) {
                add(&mut found, game, p);
            } else if game == GameId::S4 && GameId::ALL.iter().any(|g| entry(&p, |n| g.is_in(&p.join(n))).is_some()) {
                // a folder with the folders of several games
                look_in(&p, &mut found);
            } else {
                log::warn!("{}: {} is not in {}", game.variable(), game.title(), p.display());
            }
        }
    }
    for folder in given.iter().chain(&wusel_formats::home::near()) {
        look_in(folder, &mut found);
    }
    for game in GameId::ALL {
        if let Some(p) = game.ubisoft_id().and_then(install::ubisoft_folder).filter(|p| game.is_in(p)) {
            add(&mut found, game, p);
        }
    }
    // Settlers IV has its own search, which also unpacks the Gold Edition
    if !found.games.contains_key(&GameId::S4)
        && let Some(p) = install::find()
    {
        add(&mut found, GameId::S4, p);
    }
    for p in install::copies().into_iter().filter(|p| GameId::S4.is_in(p)) {
        add(&mut found, GameId::S4, p);
    }
    // the others often lie next to it
    if let Some(next_to) = found.games.get(&GameId::S4).and_then(|l| l.first()?.parent()).map(Path::to_path_buf) {
        look_in(&next_to, &mut found);
    }
    const PLACES: [&str; 5] = [
        "Program Files (x86)/Ubisoft/Ubisoft Game Launcher/games",
        "Program Files/Ubisoft/Ubisoft Game Launcher/games",
        "GOG Games",
        "GOG",
        "Program Files (x86)/GOG Galaxy/Games",
    ];
    for drive in install::drives() {
        for place in PLACES {
            look_in(&drive.join(place), &mut found);
        }
    }
    // Linux launchers and unpacked installers
    if let Some(home) = std::env::var_os("HOME").map(PathBuf::from) {
        for place in ["GOG Games", "Games", "Games/Heroic"] {
            look_in(&home.join(place), &mut found);
        }
    }
    for (game, list) in &found.games {
        for p in list {
            log::info!("{}: {}", game.title(), p.display());
        }
    }
    for p in &found.tenth {
        log::info!("The Settlers II 10th Anniversary: {}", p.display());
    }
    found
}

/// In the folder of II: what somebody can have besides it, each in a folder of its own.
const ADD_ONS: &str = "Add-ons";

/// Games in `folder` itself or in the folders directly in it, and what is an add-on of one of them.
fn look_in(folder: &Path, found: &mut Found) {
    let mut folders: Vec<PathBuf> =
        std::fs::read_dir(folder).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
    folders.sort();
    folders.insert(0, folder.to_path_buf());
    // (I's folder `loca` alone would do as a copy of it: but it is a part of one)
    let whole: Vec<GameId> = GameId::ALL.into_iter().filter(|g| g.is_in(folder)).collect();
    for p in &folders {
        for game in GameId::ALL.into_iter().filter(|g| g.is_in(p) && (p == folder || !whole.contains(g))) {
            add(found, game, p.clone());
        }
        if is_tenth(p) {
            add_to(&mut found.tenth, p.clone());
        }
        let add_ons = entry(p, |n| n.eq_ignore_ascii_case(ADD_ONS)).and_then(|a| std::fs::read_dir(a).ok());
        let mut add_ons: Vec<PathBuf> = add_ons.into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
        add_ons.sort();
        for a in add_ons {
            if is_tenth(&a) {
                add_to(&mut found.tenth, a);
            } else if GameId::Wl.is_in(&a) {
                add(found, GameId::Wl, a);
            }
        }
    }
}

/// Widelands as it is installed here.
pub struct Widelands {
    pub files: Arc<wusel_formats_wl::Files>,
    /// Its own translations, in the language of [`speak`].
    pub texts: Arc<Texts>,
    pub data: Arc<WlData>,
}

static LANGUAGE: Mutex<String> = Mutex::new(String::new());

/// The language for the texts of games that have them in their files: `de`,
/// `zh-Hans`. English if nobody tells.
pub fn speak(language: &str) {
    *LANGUAGE.lock().unwrap() = language.into();
}

/// Widelands from the copy in use: its tribes and land are read once.
pub fn widelands() -> Result<Arc<Widelands>, String> {
    static READ: Mutex<Option<Read>> = Mutex::new(None);
    read(&READ, "")
}

/// The same with what a scenario brings with it: units and texts. `scenario`:
/// its folder, see [`scenario_folder`]; empty: only Widelands.
pub fn widelands_with(scenario: &str) -> Result<Arc<Widelands>, String> {
    static READ: Mutex<Option<Read>> = Mutex::new(None);
    if scenario.is_empty() { widelands() } else { read(&READ, scenario) }
}

/// Where Widelands has scenarios.
const SCENARIOS: [(&str, &str); 3] = [("campaigns", "scenario"), ("maps/SP_Scenarios", "map"), ("maps/MP_Scenarios", "mp_scenario")];

/// The folder in Widelands' files that a scenario is in, by its name: `emp01`.
pub fn scenario_folder(name: &str) -> Result<String, String> {
    let files = &widelands()?.files;
    let all = SCENARIOS.iter().map(|(place, _)| format!("{place}/{name}.wmf"));
    let plain = !name.contains(['/', '\\', ':']);
    all.into_iter().find(|f| plain && files.exists(&format!("{f}/elemental"))).ok_or_else(|| format!("Widelands' files have no scenario {name}"))
}

/// What scenarios leave for later ones, by `campaign/scenario`: the client
/// keeps it, see [`keep`].
static KEPT: Mutex<BTreeMap<String, String>> = Mutex::new(BTreeMap::new());

/// Tells what scenarios have left so far.
pub fn keep(all: BTreeMap<String, String>) {
    *KEPT.lock().unwrap() = all;
}

pub fn kept() -> BTreeMap<String, String> {
    KEPT.lock().unwrap().clone()
}

/// Folder, language and scenario, and what was read there.
type Read = ((PathBuf, String, String), Arc<Widelands>);

fn read(last: &Mutex<Option<Read>>, scenario: &str) -> Result<Arc<Widelands>, String> {
    let folder = folder(GameId::Wl).ok_or("the files of Widelands are missing")?;
    let wanted = (folder, LANGUAGE.lock().unwrap().clone(), scenario.to_string());
    let mut read = last.lock().unwrap();
    if let Some((_, found)) = read.as_ref().filter(|r| r.0 == wanted) {
        return Ok(found.clone());
    }
    let mut files = wusel_formats_wl::Files::new();
    files.mount("", &wanted.0).map_err(|e| e.to_string())?;
    let group = SCENARIOS.iter().find_map(|(place, group)| Some(format!("{group}_{}", scenario.strip_prefix(place)?.trim_start_matches('/').to_lowercase())));
    let groups: Vec<&str> = group.iter().map(|g| g.as_str()).collect();
    let texts = Texts::read_with(&files, &wanted.1, &groups);
    let translate = |m: &wusel_formats_wl::lua::Message| texts.message(m);
    let options = wusel_formats_wl::Options { translate: Some(&translate), scenario: Some(scenario).filter(|s| !s.is_empty()) };
    let data = wusel_formats_wl::load(&files, &[], &options).map_err(|e| e.to_string())?;
    let found = Arc::new(Widelands { files: Arc::new(files), texts: Arc::new(texts), data: Arc::new(data) });
    *read = Some((wanted, found.clone()));
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every game is told from the others by its files, whatever the case of
    /// their names.
    #[test]
    fn games_are_recognised() {
        let dir = std::env::temp_dir().join(format!("wusel-games-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        // (Windows finds `Gfx` where there is `gfx`)
        let tenth = ["settings/buildings.xml", "Character/x", "buildings/x", "Gfx/x", "Map/x"].map(|f| format!("tenth/data/{f}"));
        let games = ["one/loca/SPAE.PA", "two/data/map_0_z.lst", "two/GFX/PALETTE/x", "three/Gfx/Siedler3_00.dat", "three/Map/x", "four/Gfx/2.gfx", "four/Map/x", "none/x", "second/DATA/MAP_0_Z.LST", "second/GFX/PALETTE/x"];
        for f in games.into_iter().chain(tenth.iter().map(String::as_str)) {
            let p = dir.join(f);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, b"").unwrap();
        }
        let mut found = Found::default();
        look_in(&dir, &mut found);
        look_in(&dir, &mut found);
        // (whoever hands over the folder itself)
        look_in(&dir.join("tenth"), &mut found);
        assert_eq!(found.tenth, [dir.join("tenth")]);
        let names: Vec<_> = found
            .games
            .iter()
            .flat_map(|(g, l)| l.iter().map(|p| (*g, p.file_name().unwrap().to_str().unwrap())))
            .collect();
        let s2 = [(GameId::S2, "second"), (GameId::S2, "two")];
        assert_eq!(names, [[(GameId::S4, "four"), (GameId::S1, "one")], s2, [(GameId::S3, "three"); 2]].concat()[..5]);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// The folder of II may have nothing but its add-ons: then it is no game.
    #[test]
    fn add_ons_of_a_game() {
        let dir = std::env::temp_dir().join(format!("wusel-add-ons-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let tenth = ["settings/buildings.xml", "character/x", "buildings/x"].map(|f| format!("The Settlers II/Add-ons/10th Anniversary/data/{f}"));
        for f in tenth.iter().map(String::as_str).chain(["The Settlers IV/Plugins/HDPatch/paks/x"]) {
            let p = dir.join(f);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, b"").unwrap();
        }
        let mut found = Found::default();
        look_in(&dir, &mut found);
        assert_eq!(found.tenth, [dir.join("The Settlers II/Add-ons/10th Anniversary")]);
        assert!(found.games.is_empty());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

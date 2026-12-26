// SPDX-License-Identifier: GPL-3.0-or-later

//! What takes longer than a picture: saving, checking the whole map, making random maps. All of
//! it happens in one thread, on a copy of the map, while people go on painting.

use crate::script::game_id;
use std::{
    collections::VecDeque,
    path::{Path, PathBuf},
    sync::{
        Arc,
        mpsc::{Receiver, Sender, TryRecvError, channel},
    },
    thread::JoinHandle,
};
use wusel_input::draw::Image;
use wusel_map::{
    check::{self, Problem},
    doc::{Document, Game, Script},
    fair::{self, Fairness},
    file,
    formats::{self, Loss, Lost},
    heights,
    houses::Houses,
    land,
    picture::{Layout, Picture, render},
};
use wusel_mapgen::{Generator, Recipe, sketch::Trouble};
use wusel_match::modes::Mode;

/// What is known about a map after looking at all of it.
#[derive(Default)]
pub struct Study {
    /// Of the map it is about, see `Editor::state`.
    pub state: u64,
    pub problems: Vec<Problem>,
    pub fair: Option<Fairness>,
    /// By point: the number of the connected land, 1 is the largest.
    pub lands: Vec<u32>,
    pub sizes: Vec<usize>,
    pub areas: land::Areas,
    pub steep: Vec<usize>,
    /// What the game's own file would lose.
    pub losses: Vec<Loss>,
}

pub enum Task {
    /// The map as the working file. `state`: which one it is. `auto`: nobody asked for it.
    Save { doc: Arc<Document>, path: PathBuf, state: u64, auto: bool },
    /// The map in the format of its game, and its script beside it if the match looks there.
    /// `script`: there is one from the last time.
    Export { doc: Arc<Document>, path: PathBuf, script: bool },
    Study { doc: Arc<Document>, state: u64, houses: Option<Arc<dyn Houses>> },
    /// The map as a file for a match.
    Try { doc: Arc<Document> },
    /// A random map; `picture`: only show what it would be. Of those for the same `place` only the
    /// newest counts.
    Make { recipe: Box<Recipe>, picture: bool, number: u64, place: usize },
}

pub enum Done {
    Saved { path: PathBuf, state: u64, auto: bool },
    Exported { path: PathBuf, script: Option<PathBuf> },
    /// Writing did not work: what the system says.
    Failed { path: PathBuf, why: String, auto: bool },
    Study(Box<Study>),
    /// Name and file.
    Try(Vec<u8>),
    NoTry(String),
    Drawn { image: Image, number: u64, place: usize, troubles: Vec<Trouble> },
    Made { doc: Box<Document>, number: u64 },
    NotMade { why: String, number: u64, place: usize },
}

pub struct Keeper {
    tasks: Option<Sender<Task>>,
    done: Receiver<Done>,
    thread: Option<JoinHandle<()>>,
}

impl Default for Keeper {
    fn default() -> Self {
        let (tasks, asked) = channel();
        let (send, done) = channel();
        let thread = std::thread::Builder::new().name("map editor".into()).spawn(move || work(&asked, &send));
        let thread = thread.map_err(|e| log::error!("no thread for the map editor: {e}")).ok();
        Keeper { tasks: Some(tasks), done, thread }
    }
}

impl Keeper {
    pub fn ask(&self, t: Task) {
        // without a thread nothing would ever be saved: then it takes a moment, but it happens
        if let Some(Err(e)) = self.tasks.as_ref().map(|s| s.send(t)) {
            log::error!("the map editor's thread is gone");
            if let Task::Save { doc, path, .. } = e.0
                && let Err(e) = write(&doc, &path)
            {
                log::error!("{}: {e}", path.display());
            }
        }
    }

    pub fn take(&self) -> Option<Done> {
        self.done.try_recv().ok()
    }
}

impl Drop for Keeper {
    /// What was to be saved is saved.
    fn drop(&mut self) {
        self.tasks = None;
        if let Some(t) = self.thread.take() {
            _ = t.join();
        }
    }
}

fn write(doc: &Document, path: &Path) -> wusel_map::Result<()> {
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)?;
    }
    file::save(doc, path)
}

fn work(asked: &Receiver<Task>, send: &Sender<Done>) {
    let mut waiting: VecDeque<Task> = VecDeque::new();
    let mut open = true;
    loop {
        // everything that has come in the meantime
        loop {
            match asked.try_recv() {
                Ok(t) => waiting.push_back(t),
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    open = false;
                    break;
                }
            }
        }
        if !open {
            // nobody listens any more: only files count
            waiting.retain(|t| matches!(t, Task::Save { .. } | Task::Export { .. }));
        }
        // of studies and random maps only the newest counts
        let newest = |f: fn(&Task) -> bool| waiting.iter().rposition(f);
        let study = newest(|t| matches!(t, Task::Study { .. }));
        let place_of = |t: &Task| if let Task::Make { place, .. } = t { Some(*place) } else { None };
        let places: Vec<Option<usize>> = waiting.iter().map(place_of).collect();
        let mut n = 0;
        waiting.retain(|t| {
            n += 1;
            match t {
                Task::Study { .. } => Some(n - 1) == study,
                Task::Make { .. } => !places[n..].contains(&places[n - 1]),
                _ => true,
            }
        });
        let Some(task) = waiting.pop_front() else {
            match open.then(|| asked.recv()) {
                Some(Ok(t)) => waiting.push_back(t),
                _ => return,
            }
            continue;
        };
        let answer = match task {
            Task::Save { doc, path, state, auto } => match write(&doc, &path) {
                Ok(()) => Done::Saved { path, state, auto },
                Err(e) => Done::Failed { path, why: e.to_string(), auto },
            },
            Task::Export { doc, path, script } => match export(&doc, &path, script) {
                Ok(script) => Done::Exported { path, script },
                Err(e) => Done::Failed { path, why: e.to_string(), auto: false },
            },
            Task::Study { doc, state, houses } => Done::Study(Box::new(study_of(&doc, state, houses.as_deref()))),
            Task::Try { doc } => match formats::for_playing(&doc) {
                Ok(bytes) => Done::Try(bytes),
                Err(e) => Done::NoTry(e.to_string()),
            },
            Task::Make { recipe, picture, number, place } => make_map(&recipe, picture, number, place),
        };
        if send.send(answer).is_err() {
            open = false;
        }
    }
}

fn export(doc: &Document, path: &Path, script: bool) -> wusel_map::Result<Option<PathBuf>> {
    let format = formats::Format::for_game(doc.ground()).ok_or_else(|| wusel_map::Error::Invalid("this game has no map files that can be written".into()))?;
    let bytes = formats::write(doc, format)?;
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)?;
    }
    file::save_bytes(&bytes, path)?;
    let Some(beside) = wusel_match::script::place_beside(game_id(doc.ground()), path) else { return Ok(None) };
    let Some(text) = Mode::text_beside(doc) else {
        if script {
            // (it would go on with the map)
            std::fs::remove_file(beside).or_else(|e| if e.kind() == std::io::ErrorKind::NotFound { Ok(()) } else { Err(e) })?;
        }
        return Ok(None);
    };
    file::save_bytes(text.as_bytes(), &beside)?;
    Ok(Some(beside))
}

pub fn study_of(doc: &Document, state: u64, houses: Option<&dyn Houses>) -> Study {
    let grid = doc.grid();
    let lands = land::Lands::of(doc);
    let players = doc.info().players.iter().zip(1..=u8::MAX);
    let starts: Vec<(u8, usize)> = players.filter_map(|(p, n)| p.start.and_then(|(x, y)| Some((n, grid.index(x, y)?)))).collect();
    let areas = land::Areas::new(doc, &starts, &lands);
    let mut losses = formats::Format::for_game(doc.ground()).map_or(Vec::new(), |f| formats::losses(doc, f));
    let beside = wusel_match::script::place_beside(game_id(doc.ground()), Path::new(""));
    if beside.is_some() && doc.info().script.as_ref().is_some_and(Script::is_own) {
        // (they lie beside the map)
        losses.retain(|l| !matches!(l.what, Lost::Script | Lost::Places));
    }
    Study {
        state,
        problems: check::check_with(doc, houses),
        fair: fair::fairness(doc),
        lands: lands.number,
        sizes: lands.sizes,
        areas,
        steep: heights::too_steep(doc),
        losses,
    }
}

fn make_map(recipe: &Recipe, picture: bool, number: u64, place: usize) -> Done {
    let failed = |e: wusel_mapgen::Error| Done::NotMade { why: e.to_string(), number, place };
    let clear = |p: &Picture| Image {
        w: p.width as u32,
        h: p.height as u32,
        rgba: p.rgb.chunks_exact(3).flat_map(|c| [c[0], c[1], c[2], if c == [0; 3] { 0 } else { 255 }]).collect(),
    };
    // Settlers I would make this one itself
    if let Some(world) = recipe.world_map() {
        return match world {
            Ok(doc) if picture => Done::Drawn { image: clear(&render(&doc, 420, Layout::Slanted)), number, place, troubles: Vec::new() },
            Ok(doc) => Done::Made { doc: Box::new(doc), number },
            Err(e) => failed(e),
        };
    }
    let mut g = match Generator::new(recipe) {
        Ok(g) => g,
        Err(e) => return failed(e),
    };
    while g.step() {}
    if picture {
        let p = g.preview(420, recipe.game().is_slanted(), false).with_starts();
        return Done::Drawn { image: clear(&p), number, place, troubles: g.troubles().to_vec() };
    }
    match g.finish() {
        Ok(m) => Done::Made { doc: Box::new(m.doc), number },
        Err(e) => failed(e),
    }
}

// ---- files ----

/// A name for a file: nothing a system could take for something else.
pub fn file_name(title: &str) -> String {
    let good = |c: char| if c.is_alphanumeric() || " -_()'".contains(c) { c } else { '_' };
    let name: String = title.trim().chars().map(good).take(80).collect();
    let name = name.trim().trim_matches('.').to_string();
    if name.is_empty() { "map".into() } else { name }
}

/// So many older copies of a map are kept next to the newest.
const COPIES: usize = 3;

/// Where the next copy that nobody asked for goes, after the older ones have moved on.
/// A file for a map that has none yet: no other map is written over.
pub fn free_path(folder: &Path, title: &str, extension: &str) -> PathBuf {
    let name = file_name(title);
    let path = |n: u32| folder.join(if n == 1 { format!("{name}.{extension}") } else { format!("{name} {n}.{extension}") });
    // (what lies beside a map of the game itself would belong to it)
    let is_taken = |p: &Path| p.exists() || extension != file::EXTENSION && p.with_extension("lua").exists();
    (1..1000).map(path).find(|p| !is_taken(p)).unwrap_or_else(|| path(1000))
}

pub fn autosave_path(folder: &Path, title: &str) -> PathBuf {
    let name = |n: usize| folder.join(format!("{}~{n}.{}", file_name(title), file::EXTENSION));
    for n in (1..COPIES).rev() {
        _ = std::fs::rename(name(n), name(n + 1));
    }
    name(1)
}

/// The copies that are left in the folder, the newest first: after a crash the client can offer
/// them.
pub fn rescued(folder: &Path) -> Vec<PathBuf> {
    let mut all: Vec<(std::time::SystemTime, PathBuf)> = std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .filter_map(|e| {
            let e = e.ok()?;
            let path = e.path();
            let ours = path.extension().is_some_and(|x| x == file::EXTENSION) && path.file_stem()?.to_string_lossy().contains('~');
            ours.then_some((e.metadata().ok()?.modified().ok()?, path))
        })
        .collect();
    all.sort_by(|a, b| b.cmp(a));
    all.into_iter().map(|a| a.1).collect()
}

/// All copies of a map that is saved now.
pub fn forget_copies(folder: &Path, title: &str) {
    for n in 1..=COPIES {
        _ = std::fs::remove_file(folder.join(format!("{}~{n}.{}", file_name(title), file::EXTENSION)));
    }
}

/// Whether the original game has files with maps. (Settlers I has none: its maps are played from
/// the editor's own file.)
pub fn has_files(game: Game) -> bool {
    formats::Format::for_game(game).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_of_files() {
        assert_eq!(file_name("My map: 1/2"), "My map_ 1_2");
        assert_eq!(file_name(" .. "), "__");
        assert_eq!(file_name(""), "map");
        assert_eq!(file_name("Зима"), "Зима");
    }

    #[test]
    fn what_was_to_be_saved_is_saved_when_the_editor_goes() {
        let folder = std::env::temp_dir().join(format!("wusel-map-ui-keep-{}", std::process::id()));
        let doc = Arc::new(Document::new(Game::S4, 0, 64, 64).unwrap());
        let keeper = Keeper::default();
        for n in 0..5 {
            keeper.ask(Task::Study { doc: doc.clone(), state: n, houses: None });
        }
        let first = autosave_path(&folder, "Test");
        keeper.ask(Task::Save { doc: doc.clone(), path: first.clone(), state: 1, auto: true });
        drop(keeper);
        assert_eq!(file::load(&first).unwrap(), *doc);
        let second = autosave_path(&folder, "Test");
        assert_eq!(first, second);
        assert_eq!(rescued(&folder).len(), 1, "the older one has moved on");
        assert!(!first.exists());
        forget_copies(&folder, "Test");
        assert!(rescued(&folder).is_empty());
        _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_script_goes_with_its_map() {
        let folder = std::env::temp_dir().join(format!("wusel-map-ui-beside-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let of = |game, source: &str| {
            let mut doc = Document::new(game, 0, 64, 64).unwrap();
            let mut ed = wusel_map::edit::Editor::new(doc);
            ed.edit_info("script", |i| {
                i.script = (!source.is_empty()).then(|| Script { game, language: Script::OWN.into(), source: source.into() });
                i.places = vec![wusel_map::doc::Place { name: "old mill".into(), x: 20, y: 30, radius: 5 }];
            });
            doc = ed.doc().clone();
            doc
        };
        let lost = |doc: &Document| study_of(doc, 0, None).losses.iter().filter(|l| matches!(l.what, Lost::Script)).count();
        std::fs::write(folder.join("Mill.lua"), "print('of somebody else')").unwrap();
        for (game, extension) in [(Game::S4, "map"), (Game::S3, "map")] {
            let path = free_path(&folder, "Mill", extension);
            assert!(!path.ends_with("Mill.map"), "{path:?}");
            let source = "-- my map\nmap{ about = 'The mill' }\nprint(area('old mill').radius)";
            let doc = of(game, source);
            assert_eq!(lost(&doc), 0);
            let beside = export(&doc, &path, false).unwrap().unwrap();
            assert_eq!(wusel_match::script::beside(game_id(game), &path).as_ref(), Some(&beside));
            let mode = Mode::of_map(&beside).unwrap();
            assert_eq!((mode.head.about[0].1.as_str(), mode.text.lines().count()), ("The mill", 3));
            // without a script the old one goes, but only if it came from here
            let doc = of(game, "");
            assert!(export(&doc, &path, false).unwrap().is_none() && beside.exists());
            assert!(export(&doc, &path, true).unwrap().is_none() && !beside.exists());
            assert!(export(&doc, &path, true).unwrap().is_none());
            std::fs::remove_file(path).unwrap();
        }
        let doc = of(Game::S2, "print(1)");
        assert_eq!(lost(&doc), 1);
        assert!(export(&doc, &folder.join("two.swd"), false).unwrap().is_none() && !folder.join("two.lua").exists());
        std::fs::remove_dir_all(&folder).unwrap();
    }
}

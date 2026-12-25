// SPDX-License-Identifier: GPL-3.0-or-later

//! What somebody did last is there again the next time: how a free game was arranged, the page of
//! random maps, the lists of the menu, the tools of the map editor, the speed of replays. One file,
//! `remembered.json`, beside the settings, which are what somebody has decided. And the matches with
//! a name, a file each in `matches/`.

use crate::paths;
use serde_json::{Map, Value};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Mutex, OnceLock};
use wusel_menu::world::Plan;

type Known = Map<String, Value>;

/// Everything in the file, since somebody asked for it.
static KNOWN: Mutex<Option<Known>> = Mutex::new(None);

fn path() -> PathBuf {
    paths::user_dir().join("remembered.json")
}

fn read(path: &Path) -> Known {
    let Ok(data) = std::fs::read(path) else { return Known::new() };
    match serde_json::from_slice(&data) {
        Ok(Value::Object(all)) => all,
        _ => {
            log::warn!("{} cannot be read: nothing is known of the last time", path.display());
            Known::new()
        }
    }
}

fn write(all: &Value) {
    let p = path();
    if let Err(e) = wusel_files::replace(&p, all.to_string().as_bytes()) {
        log::warn!("writing {}: {e}", p.display());
    }
}

/// The disk may take its time: nobody waits for it, and of several changes only the last counts.
fn write_soon(all: Value) {
    static WRITER: OnceLock<Option<Sender<Value>>> = OnceLock::new();
    let writer = WRITER.get_or_init(|| {
        let (send, asked) = channel::<Value>();
        let work = move || {
            while let Ok(all) = asked.recv() {
                write(&asked.try_iter().last().unwrap_or(all));
            }
        };
        std::thread::Builder::new().name("remember".into()).spawn(work).map(|_| send).ok()
    });
    match writer {
        Some(w) => _ = w.send(all).map_err(|e| write(&e.0)),
        None => write(&all),
    }
}

fn known<T>(f: impl FnOnce(&mut Known) -> T) -> T {
    let mut all = KNOWN.lock().unwrap_or_else(|e| e.into_inner());
    f(all.get_or_insert_with(|| read(&path())))
}

/// `null`: nothing is known.
pub fn get(what: &str) -> Value {
    known(|all| all.get(what).cloned().unwrap_or_default())
}

pub fn set(what: &str, v: Value) {
    known(|all| {
        if all.get(what) != Some(&v) {
            all.insert(what.into(), v);
            write_soon(Value::Object(all.clone()));
        }
    });
}

/// As on the first day. (Matches with a name stay, like presets.)
pub fn forget() {
    known(|all| {
        all.clear();
        write_soon(Value::Object(Known::new()));
    });
}

// ---- matches with a name ----

const ENDING: &str = "json";

fn folder() -> PathBuf {
    paths::user_dir().join("matches")
}

/// Its file; `None`: no name of ours.
fn file(folder: &Path, id: &str) -> Option<PathBuf> {
    let ours = !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
    ours.then(|| folder.join(format!("{id}.{ENDING}")))
}

pub fn plans() -> Vec<Plan> {
    plans_in(&folder())
}

fn plans_in(folder: &Path) -> Vec<Plan> {
    let files = std::fs::read_dir(folder).into_iter().flatten().flatten().map(|e| e.path());
    let one = |path: PathBuf| {
        let id = path.file_stem()?.to_str()?.to_owned();
        if file(folder, &id).as_ref() != Some(&path) {
            return None;
        }
        let read = std::fs::read(&path).ok().and_then(|data| Plan::read(&serde_json::from_slice(&data).ok()?));
        if read.is_none() {
            log::warn!("{} is no match", path.display());
        }
        Some(Plan { id, ..read? })
    };
    let mut all: Vec<Plan> = files.filter_map(one).collect();
    all.sort_by(|a, b| a.id.cmp(&b.id));
    all
}

pub fn save_plan(p: &Plan) -> std::io::Result<()> {
    save_in(&folder(), p)
}

fn save_in(folder: &Path, p: &Plan) -> std::io::Result<()> {
    let Some(path) = file(folder, &p.id) else { return Err(std::io::ErrorKind::InvalidInput.into()) };
    wusel_files::replace(&path, p.to_json().to_string().as_bytes())
}

pub fn delete_plan(id: &str) -> std::io::Result<()> {
    delete_in(&folder(), id)
}

fn delete_in(folder: &Path, id: &str) -> std::io::Result<()> {
    let Some(path) = file(folder, id) else { return Ok(()) };
    match std::fs::remove_file(path) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wusel_menu::world::Recipe;

    fn folder(name: &str) -> PathBuf {
        let f = std::env::temp_dir().join(format!("wusel-{name}-{}", std::process::id()));
        _ = std::fs::remove_dir_all(&f);
        f
    }

    #[test]
    fn matches_with_a_name() {
        let f = folder("matches");
        assert!(plans_in(&f).is_empty());
        let plan = |id: &str, name: &str| Plan { id: id.into(), name: name.into(), recipe: Some(Recipe { seed: "otter".into(), ..Recipe::default() }), ..Plan::default() };
        let (a, b) = (plan("match-0000000a", "Friday"), plan("match-0000000b", "Räuber & Co"));
        save_in(&f, &b).unwrap();
        save_in(&f, &a).unwrap();
        // (somebody else's file, and a damaged one)
        std::fs::write(f.join("notes.txt"), "bread").unwrap();
        std::fs::write(f.join("match-0000000c.json"), "{").unwrap();
        assert_eq!(plans_in(&f), [a.clone(), b]);
        // nothing leaves the folder
        assert!(save_in(&f, &plan("../settings", "x")).is_err());
        delete_in(&f, "../settings").unwrap();
        delete_in(&f, "match-0000000b").unwrap();
        delete_in(&f, "match-0000000b").unwrap();
        assert_eq!(plans_in(&f), [a]);
        std::fs::remove_dir_all(&f).unwrap();
    }

    #[test]
    fn a_damaged_file_is_as_if_there_were_none() {
        let f = folder("remembered");
        std::fs::create_dir_all(&f).unwrap();
        let p = f.join("remembered.json");
        assert!(read(&p).is_empty());
        for text in ["", "[1]", "{\"menu\": "] {
            std::fs::write(&p, text).unwrap();
            assert!(read(&p).is_empty(), "{text}");
        }
        std::fs::write(&p, "{\"replay_speed\": 2.0}").unwrap();
        assert_eq!(read(&p)["replay_speed"], 2.0);
        std::fs::remove_dir_all(&f).unwrap();
    }
}

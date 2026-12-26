// SPDX-License-Identifier: GPL-3.0-or-later

//! What somebody did last is there again the next time: how a free game was arranged, the page of
//! random maps, the lists of the menu, the tools of the map editor, the speed of replays. One file,
//! `remembered.json`, beside the settings, which are what somebody has decided. And the matches with
//! a name, a file each in `matches/`, and what somebody sets at the beginning of every match, in
//! `starts/`.

use crate::paths;
use serde_json::{Map, Value};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Mutex, OnceLock};
use wusel_menu::world::{MyStart, Plan};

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

/// Everything of ours in there, by its id.
fn read_in<T>(folder: &Path, read: impl Fn(Value) -> Option<T>) -> Vec<(String, T)> {
    let files = std::fs::read_dir(folder).into_iter().flatten().flatten().map(|e| e.path());
    let one = |path: PathBuf| {
        let id = path.file_stem()?.to_str()?.to_owned();
        if file(folder, &id).as_ref() != Some(&path) {
            return None;
        }
        let known = std::fs::read(&path).ok().and_then(|data| read(serde_json::from_slice(&data).ok()?));
        if known.is_none() {
            log::warn!("{} cannot be read", path.display());
        }
        Some((id, known?))
    };
    let mut all: Vec<(String, T)> = files.filter_map(one).collect();
    all.sort_by(|a, b| a.0.cmp(&b.0));
    all
}

pub fn plans() -> Vec<Plan> {
    plans_in(&folder())
}

fn plans_in(folder: &Path) -> Vec<Plan> {
    read_in(folder, |v| Plan::read(&v)).into_iter().map(|(id, p)| Plan { id, ..p }).collect()
}

pub fn save_plan(p: &Plan) -> std::io::Result<()> {
    save_in(&folder(), &p.id, &p.to_json())
}

fn save_in(folder: &Path, id: &str, v: &Value) -> std::io::Result<()> {
    let Some(path) = file(folder, id) else { return Err(std::io::ErrorKind::InvalidInput.into()) };
    wusel_files::replace(&path, v.to_string().as_bytes())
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

// ---- the beginning of every match ----

fn starts_folder() -> PathBuf {
    paths::user_dir().join("starts")
}

/// What somebody sets at the beginning, the oldest first; without words.
pub fn starts() -> Vec<MyStart> {
    starts_in(&starts_folder())
}

fn starts_in(folder: &Path) -> Vec<MyStart> {
    let mut all: Vec<MyStart> = read_in(folder, |v| serde_json::from_value(v).ok()).into_iter().map(|(id, s): (_, MyStart)| MyStart { id, ..s }).collect();
    all.sort_by_key(|s| s.added);
    all
}

pub fn save_start(s: &MyStart) -> std::io::Result<()> {
    save_in(&starts_folder(), &s.id, &serde_json::to_value(s)?)
}

pub fn delete_start(id: &str) -> std::io::Result<()> {
    delete_in(&starts_folder(), id)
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
        save_in(&f, &b.id, &b.to_json()).unwrap();
        save_in(&f, &a.id, &a.to_json()).unwrap();
        // (somebody else's file, and a damaged one)
        std::fs::write(f.join("notes.txt"), "bread").unwrap();
        std::fs::write(f.join("match-0000000c.json"), "{").unwrap();
        assert_eq!(plans_in(&f), [a.clone(), b]);
        // nothing leaves the folder
        assert!(save_in(&f, "../settings", &a.to_json()).is_err());
        delete_in(&f, "../settings").unwrap();
        delete_in(&f, "match-0000000b").unwrap();
        delete_in(&f, "match-0000000b").unwrap();
        assert_eq!(plans_in(&f), [a]);
        std::fs::remove_dir_all(&f).unwrap();
    }

    #[test]
    fn beginnings_in_the_order_they_were_made() {
        let f = folder("starts");
        let start = |id: &str, added: u64| MyStart { id: id.into(), name: "Räuber".into(), added, habits: serde_json::json!({ "carriers": 9 }), ..MyStart::default() };
        let (a, b) = (start("start-0000000a", 7), start("start-0000000b", 3));
        for s in [&a, &b] {
            save_in(&f, &s.id, &serde_json::to_value(s).unwrap()).unwrap();
        }
        assert_eq!(starts_in(&f), [b, a]);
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
